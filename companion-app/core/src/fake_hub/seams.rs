//! Fakes for the other seams, next to [`super::FakeHub`]: a clock you move, a sleeper that never
//! sleeps, a key source with a fixed seed and a sequence store in memory. All are `Send + Sync`
//! like the traits they implement.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::clock::{Cancelled, Clock, Sleeper};
use crate::hub::{SeqError, SeqStore};
use crate::key::{KeyError, KeySource};
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// A clock that stands still until it is moved.
#[derive(Debug)]
pub struct FakeClock(AtomicI64);

impl FakeClock {
    /// A clock at `t` unix seconds.
    pub fn new(t: i64) -> Self {
        Self(AtomicI64::new(t))
    }
    /// Move the clock on by `secs`.
    pub fn advance(&self, secs: i64) {
        self.0.fetch_add(secs, Ordering::SeqCst);
    }
}

impl Clock for FakeClock {
    fn now_unix(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
}

/// A clock that returns `start` and then moves on by `step` at every reading.
#[derive(Debug)]
pub struct StepClock {
    next: AtomicI64,
    step: i64,
}

impl StepClock {
    /// A clock whose first reading is `start`.
    pub fn new(start: i64, step: i64) -> Self {
        Self {
            next: AtomicI64::new(start),
            step,
        }
    }
}

impl Clock for StepClock {
    fn now_unix(&self) -> i64 {
        self.next.fetch_add(self.step, Ordering::SeqCst)
    }
}

type PollHook = Box<dyn Fn(usize) + Send + Sync>;

/// A sleeper that never sleeps: it moves a [`FakeClock`] on, counts the sleeps and runs a hook.
pub struct FakeSleeper {
    clock: Arc<FakeClock>,
    polls: AtomicUsize,
    hook: Mutex<Option<PollHook>>,
    cancel_at: AtomicUsize,
}

impl FakeSleeper {
    /// A sleeper that advances `clock` by the length of each sleep.
    pub fn new(clock: Arc<FakeClock>) -> Self {
        Self {
            clock,
            polls: AtomicUsize::new(0),
            hook: Mutex::new(None),
            cancel_at: AtomicUsize::new(0),
        }
    }
    /// Run `f` with the 1-based number of the sleep after each sleep.
    pub fn on_poll(&self, f: impl Fn(usize) + Send + Sync + 'static) {
        *lock(&self.hook) = Some(Box::new(f));
    }
    /// Return [`Cancelled`] from the n-th sleep (1-based).
    pub fn cancel_at(&self, n: usize) {
        self.cancel_at.store(n, Ordering::SeqCst);
    }
    /// How many times it was asked to sleep.
    pub fn count(&self) -> usize {
        self.polls.load(Ordering::SeqCst)
    }
}

impl Sleeper for FakeSleeper {
    fn sleep(&self, d: Duration) -> Result<(), Cancelled> {
        let n = self.polls.fetch_add(1, Ordering::SeqCst) + 1;
        if self.cancel_at.load(Ordering::SeqCst) == n {
            return Err(Cancelled);
        }
        self.clock.advance(i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        if let Some(h) = lock(&self.hook).as_ref() {
            h(n);
        }
        Ok(())
    }
}

/// A key source that always returns the same seed.
#[derive(Debug, Clone, Copy)]
pub struct FixedKeys(pub [u8; 32]);

impl KeySource for FixedKeys {
    fn new_seed(&self) -> Result<[u8; 32], KeyError> {
        Ok(self.0)
    }
}

/// A sequence store in memory.
#[derive(Debug, Default)]
pub struct MemSeq {
    last: Mutex<u64>,
    fail_reserve: AtomicBool,
}

impl MemSeq {
    /// The last number reserved or adopted.
    pub fn value(&self) -> u64 {
        *lock(&self.last)
    }
    /// Make every following [`reserve`](SeqStore::reserve) fail, or work again.
    pub fn fail_reserve(&self, fail: bool) {
        self.fail_reserve.store(fail, Ordering::SeqCst);
    }
}

impl SeqStore for MemSeq {
    fn reserve(&self) -> Result<u64, SeqError> {
        if self.fail_reserve.load(Ordering::SeqCst) {
            return Err(SeqError("the store is full".to_owned()));
        }
        let mut n = lock(&self.last);
        *n += 1;
        Ok(*n)
    }
    fn adopt(&self, last: u64) -> Result<(), SeqError> {
        *lock(&self.last) = last;
        Ok(())
    }
}
