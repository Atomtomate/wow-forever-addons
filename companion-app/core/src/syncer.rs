//! The background loop: when to send, what to send, and what each answer does to the schedule
//! (`docs/CONTRACT.md` §3.3), including the outage report (D7, job 5). Everything outside the loop comes through [`World`], so a test steps through hours
//! without waiting; the headless program and the tray app each implement it.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::clock::{Cancelled, Sleeper, format_utc};
use crate::config::{State, Store};
use crate::hub::{Answer, Outcome};
use crate::savedvars::Snapshot;
use crate::wire::{self, AddonList, Outage, Roster, SyncRequest, SyncResponse};
use std::collections::BTreeMap;
use std::io;
use std::time::Duration;

/// How often the loop looks at the game and the files.
pub const TICK_EVERY: Duration = Duration::from_secs(10);
/// Seconds between syncs while the game runs.
pub const RUNNING_EVERY: i64 = 60;
/// Seconds between syncs while it does not.
pub const IDLE_EVERY: i64 = 300;
/// Seconds to wait after a 429.
pub const THROTTLE_WAIT: i64 = 300;
/// Seconds between retries after the first failures.
pub const RETRY_FAST: i64 = 30;
/// Seconds between retries after [`FAST_RETRIES`] failures, never more than the normal pace.
pub const RETRY_SLOW: i64 = 120;
/// Failures in a row retried at [`RETRY_FAST`].
pub const FAST_RETRIES: u32 = 5;
/// A silence between ticks longer than this means the PC slept.
pub const RESUME_GAP: i64 = 60;
/// Seconds after a wake in which failures are not counted: the PC's own network coming back is
/// not the hub being down.
pub const RESUME_GRACE: i64 = 60;

/// Everything the loop reaches outside itself.
pub trait World {
    /// Unix seconds.
    fn now(&self) -> i64;
    /// Whether the game runs.
    fn running(&mut self) -> bool;
    /// The addon's SavedVariables files as they are now.
    fn read(&mut self) -> Snapshot;
    /// Send one sync.
    fn sync(&mut self, req: &SyncRequest) -> (SyncResponse, Answer);
    /// The hash of the member list now in the game folder, empty when there is none.
    fn roster_hash(&mut self) -> String;
    /// Write the member list.
    fn write_roster(&mut self, r: &Roster, now: i64) -> io::Result<()>;
    /// One line for the log.
    fn log(&mut self, line: &str);
}

/// The loop's memory between ticks.
#[derive(Debug)]
pub struct Syncer<'a> {
    store: &'a Store,
    revoked: bool,
    last_tick: Option<i64>,
    running: Option<bool>,
    next_due: i64,
    fails: u32,
    first_fail: Option<i64>,
    grace_until: i64,
    prev_fp: BTreeMap<String, String>,
    reported: BTreeMap<String, String>,
}

fn get<'m>(m: &'m BTreeMap<String, String>, k: &str) -> &'m str {
    m.get(k).map_or("", String::as_str)
}

impl<'a> Syncer<'a> {
    /// A loop that has sent nothing, keeping its state in `store`.
    pub fn new(store: &'a Store) -> Self {
        Self {
            revoked: store.snapshot().revoked,
            store,
            last_tick: None,
            running: None,
            next_due: 0,
            fails: 0,
            first_fail: None,
            grace_until: 0,
            prev_fp: BTreeMap::new(),
            reported: BTreeMap::new(),
        }
    }

    /// Whether the hub answered 401: this PC is no longer linked.
    pub fn revoked(&self) -> bool {
        self.revoked
    }

    fn every(&self) -> i64 {
        if self.running == Some(true) {
            RUNNING_EVERY
        } else {
            IDLE_EVERY
        }
    }

    /// Look at the game and the files, and send when something is due.
    pub fn tick(&mut self, w: &mut dyn World) {
        if self.revoked {
            return;
        }
        let now = w.now();
        if self.last_tick.is_some_and(|t| now - t > RESUME_GAP) {
            self.fails = 0;
            self.first_fail = None;
            self.grace_until = now + RESUME_GRACE;
            self.next_due = now;
        }
        self.last_tick = Some(now);

        let running = w.running();
        if self.running != Some(running) {
            self.next_due = now;
        }
        self.running = Some(running);

        let snap = w.read();
        let state = self.store.snapshot();
        let mut fps = BTreeMap::new();
        let mut dirty = false;
        for f in &snap.files {
            fps.insert(f.path.clone(), f.fingerprint.clone());
            match &f.problem {
                // Once per rewrite: a file the client is still writing is read again next tick.
                Some(p) if get(&self.reported, &f.path) != f.fingerprint => {
                    self.reported.insert(f.path.clone(), f.fingerprint.clone());
                    w.log(&format!("cannot use {}: {p}", f.path));
                }
                None if get(&state.uploaded, &f.path) != f.fingerprint => dirty = true,
                _ => {}
            }
        }
        if dirty && self.fails == 0 && fps != self.prev_fp {
            self.next_due = now;
        }
        self.prev_fp = fps;
        if now >= self.next_due {
            self.send(w, now, &snap, &state, dirty);
        }
    }

    fn send(&mut self, w: &mut dyn World, now: i64, snap: &Snapshot, state: &State, dirty: bool) {
        let mut req = SyncRequest {
            v: wire::VERSION,
            game_running: self.running == Some(true),
            ..SyncRequest::default()
        };
        if dirty {
            req.characters.clone_from(&snap.characters);
        }
        if let Some(from) = self.first_fail.filter(|_| self.fails >= 2) {
            req.outage = Some(Outage {
                from: format_utc(from),
                to: format_utc(now),
            });
        }
        if !state.roster_etag.is_empty() {
            let h = w.roster_hash();
            if !h.is_empty() && h == state.roster_hash {
                req.roster_etag.clone_from(&state.roster_etag);
            }
        }
        // By the characters' rule, and only beside them. Characters come first: the list is what
        // goes when the body would be larger than the hub takes (§3.5).
        if !req.characters.is_empty() {
            req.addons = snap.addons.clone().map(|list| AddonList { list });
            if wire::to_body(&req).is_ok_and(|body| body.len() > wire::MAX_BODY_BYTES) {
                req.addons = None;
                w.log("the addon list does not fit into the upload and is left out");
            }
        }
        let (resp, res) = w.sync(&req);
        match res.outcome {
            Outcome::Ok => {
                self.heard(w, now, snap, dirty);
                if let Some(r) = &resp.roster {
                    if let Err(e) = w.write_roster(r, now) {
                        w.log(&format!("could not write the member list: {e}"));
                    } else if !resp.roster_etag.is_empty() {
                        let h = w.roster_hash();
                        self.save(w, |st| {
                            st.roster_etag = resp.roster_etag;
                            st.roster_hash = h;
                        });
                    }
                }
            }
            Outcome::Rejected => {
                // The hub read the request and refused its body; the same files would be
                // refused again.
                w.log(&format!(
                    "the site refused a sync (status {}): {}",
                    res.status, res.error
                ));
                self.heard(w, now, snap, dirty);
            }
            Outcome::Throttled => self.next_due = now + THROTTLE_WAIT,
            Outcome::Unlinked => {
                self.revoked = true;
                self.save(w, |st| st.revoked = true);
                w.log("the site no longer knows this PC; syncing stopped. Run setup to link it again");
            }
            Outcome::Unreachable => self.failed(w, now, &res),
        }
    }

    /// The bookkeeping of any answer that shows the hub was reached.
    fn heard(&mut self, w: &mut dyn World, now: i64, snap: &Snapshot, dirty: bool) {
        if self.fails >= 2 {
            w.log(&format!(
                "the site is reachable again after {} failed requests",
                self.fails
            ));
        }
        self.fails = 0;
        self.first_fail = None;
        self.next_due = now + self.every();
        self.save(w, |st| {
            st.heard = now;
            if dirty {
                for f in snap.files.iter().filter(|f| f.ok()) {
                    st.uploaded.insert(f.path.clone(), f.fingerprint.clone());
                }
            }
        });
    }

    fn failed(&mut self, w: &mut dyn World, now: i64, res: &Answer) {
        if now < self.grace_until {
            self.next_due = now + RETRY_FAST;
            return;
        }
        self.fails += 1;
        if self.fails == 1 {
            self.first_fail = Some(now);
        }
        if self.fails <= 2 {
            w.log(&format!(
                "the site is not reachable (status {} {})",
                res.status, res.error
            ));
        }
        self.next_due = now
            + if self.fails <= FAST_RETRIES {
                RETRY_FAST
            } else {
                RETRY_SLOW.min(self.every())
            };
    }

    fn save(&self, w: &mut dyn World, f: impl FnOnce(&mut State)) {
        if let Err(e) = self.store.update(f) {
            w.log(&format!("could not save state: {e}"));
        }
    }

    /// Tick every [`TICK_EVERY`] until the hub answers 401 or `sleeper` is cancelled.
    ///
    /// # Errors
    /// [`Cancelled`] from the sleeper.
    pub fn run(&mut self, w: &mut dyn World, sleeper: &dyn Sleeper) -> Result<(), Cancelled> {
        loop {
            self.tick(w);
            if self.revoked {
                return Ok(());
            }
            sleeper.sleep(TICK_EVERY)?;
        }
    }
}

#[cfg(test)]
#[path = "syncer_tests.rs"]
mod tests;
