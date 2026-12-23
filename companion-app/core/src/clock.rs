//! Time and waiting, the two things the core never takes from the machine by itself.
//!
//! [`Clock`] says what time it is, in whole seconds since the Unix epoch (UTC); [`Sleeper`] waits
//! between two polls and can be told to stop, which is the only cancellation the core has (a
//! request in flight runs until its transport timeout; see [`crate::transport`]). The real ones,
//! [`SystemClock`] and [`SystemSleeper`], need only `std`; tests pass a fake that advances a
//! counter, so nothing in the core's tests sleeps.
//!
//! Seconds are enough: the contract stores expiry times as whole seconds, and a whole-second
//! `now` compares with them exactly as a finer one would.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Where the core reads the time. `Send + Sync`: one clock is shared by every holder.
pub trait Clock: Send + Sync {
    /// Whole seconds since 1970-01-01T00:00:00Z.
    fn now_unix(&self) -> i64;
}

/// A wait that can be cancelled.
pub trait Sleeper: Send + Sync {
    /// Wait for `d`, or return [`Cancelled`] early when the caller wants the program to stop.
    fn sleep(&self, d: Duration) -> Result<(), Cancelled>;
}

/// The wait was cancelled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("cancelled")]
pub struct Cancelled;

/// The machine's clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix(&self) -> i64 {
        match SystemTime::now().duration_since(UNIX_EPOCH) {
            Ok(d) => i64::try_from(d.as_secs()).unwrap_or(i64::MAX),
            // A clock set before 1970: count backwards, as Go's time.Unix would report it.
            Err(e) => i64::try_from(e.duration().as_secs()).map_or(i64::MIN, |s| -s),
        }
    }
}

/// A flag one thread sets to make a [`SystemSleeper`] on another return [`Cancelled`].
#[derive(Debug, Clone, Default)]
pub struct CancelFlag(Arc<AtomicBool>);

impl CancelFlag {
    /// A flag that is not set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the flag; every sleeper watching it stops at its next check.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }

    /// Take it back, for a flag that is used again.
    pub fn reset(&self) {
        self.0.store(false, Ordering::SeqCst);
    }

    /// Whether [`cancel`](Self::cancel) was called.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Sleeps on the real clock in slices of at most 100 ms, so a [`CancelFlag`] is noticed quickly.
#[derive(Debug, Clone, Default)]
pub struct SystemSleeper {
    flag: CancelFlag,
}

impl SystemSleeper {
    /// A sleeper that stops when `flag` is set.
    pub fn new(flag: CancelFlag) -> Self {
        Self { flag }
    }
}

impl Sleeper for SystemSleeper {
    fn sleep(&self, d: Duration) -> Result<(), Cancelled> {
        const SLICE: Duration = Duration::from_millis(100);
        let mut left = d;
        loop {
            if self.flag.is_cancelled() {
                return Err(Cancelled);
            }
            if left.is_zero() {
                return Ok(());
            }
            let step = left.min(SLICE);
            std::thread::sleep(step);
            left -= step;
        }
    }
}

/// Format `unix` seconds as `2006-01-02T15:04:05Z` (UTC), the log's stamp.
pub fn format_utc(unix: i64) -> String {
    let days = unix.div_euclid(86_400);
    let secs = unix.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        secs / 3600,
        secs % 3600 / 60,
        secs % 60
    )
}

/// Days since 1970-01-01 to (year, month, day) in the proleptic Gregorian calendar.
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_known_instants() {
        assert_eq!(format_utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_utc(-1), "1969-12-31T23:59:59Z");
        assert_eq!(format_utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(format_utc(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn system_clock_is_after_2020() {
        assert!(SystemClock.now_unix() > 1_577_836_800);
    }

    #[test]
    fn cancelled_sleeper_returns_at_once() {
        let flag = CancelFlag::new();
        let s = SystemSleeper::new(flag.clone());
        assert_eq!(s.sleep(Duration::ZERO), Ok(()));
        flag.cancel();
        assert_eq!(s.sleep(Duration::from_secs(3600)), Err(Cancelled));
        flag.reset();
        assert_eq!(s.sleep(Duration::ZERO), Ok(()));
    }

    #[test]
    fn short_sleep_completes() {
        let s = SystemSleeper::default();
        assert_eq!(s.sleep(Duration::from_millis(5)), Ok(()));
    }
}
