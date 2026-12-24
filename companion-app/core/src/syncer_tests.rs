//! Tests of `syncer`: the clock is a number the test moves.
use super::*;
use crate::config::ConfigDir;
use crate::savedvars::{File, Problem};
use crate::wire::{Addon, Character, RosterMember};

type Next = Box<dyn FnMut(usize, &SyncRequest) -> (SyncResponse, Answer)>;

const START: i64 = 1_794_596_400; // 2026-11-13T19:00:00Z
const TICK: i64 = 10;

struct Rig {
    now: i64,
    running: bool,
    snap: Snapshot,
    reqs: Vec<SyncRequest>,
    next: Next,
    file_hash: String,
    written: usize,
    write_fails: bool,
    logs: Vec<String>,
}

fn answer(outcome: Outcome, status: u16) -> (SyncResponse, Answer) {
    let a = Answer {
        outcome,
        status,
        error: String::new(),
        body: Vec::new(),
    };
    (SyncResponse::default(), a)
}

fn ok(etag: &str, roster: Option<Roster>) -> (SyncResponse, Answer) {
    let (_, a) = answer(Outcome::Ok, 200);
    let r = SyncResponse {
        roster_etag: etag.into(),
        roster,
        ..SyncResponse::default()
    };
    (r, a)
}

impl Rig {
    fn new() -> Self {
        Self {
            now: START,
            running: false,
            snap: Snapshot::default(),
            reqs: Vec::new(),
            next: Box::new(|_, _| ok("", None)),
            file_hash: String::new(),
            written: 0,
            write_fails: false,
            logs: Vec::new(),
        }
    }

    /// Move the clock by `secs` in ticks; the number of requests that went out.
    fn advance(&mut self, s: &mut Syncer<'_>, secs: i64) -> usize {
        let before = self.reqs.len();
        let end = self.now + secs;
        while self.now < end {
            s.tick(self);
            self.now += TICK;
        }
        self.reqs.len() - before
    }

    fn last(&self) -> &SyncRequest {
        self.reqs.last().expect("a request")
    }
}

impl World for Rig {
    fn now(&self) -> i64 {
        self.now
    }
    fn running(&mut self) -> bool {
        self.running
    }
    fn read(&mut self) -> Snapshot {
        self.snap.clone()
    }
    fn sync(&mut self, req: &SyncRequest) -> (SyncResponse, Answer) {
        self.reqs.push(req.clone());
        (self.next)(self.reqs.len(), req)
    }
    fn roster_hash(&mut self) -> String {
        self.file_hash.clone()
    }
    fn write_roster(&mut self, r: &Roster, _now: i64) -> io::Result<()> {
        if self.write_fails {
            return Err(io::Error::other("disk full"));
        }
        self.written += 1;
        self.file_hash = format!("hash-of-{}", r.members.len());
        Ok(())
    }
    fn log(&mut self, line: &str) {
        self.logs.push(line.to_owned());
    }
}

fn store() -> (tempfile::TempDir, Store) {
    let tmp = tempfile::tempdir().expect("temp");
    let st = ConfigDir::new(tmp.path()).open_store().expect("store");
    (tmp, st)
}

fn file_snap(fp: &str, chars: &[&str]) -> Snapshot {
    Snapshot {
        files: vec![File {
            path: "WTF/A.lua".into(),
            fingerprint: fp.into(),
            problem: None,
        }],
        characters: chars
            .iter()
            .map(|c| Character {
                name: (*c).into(),
                ..Character::default()
            })
            .collect(),
        addons: None,
    }
}

fn bad_snap(fp: &str) -> Snapshot {
    let mut s = file_snap(fp, &[]);
    s.files[0].problem = Some(Problem::NoDb);
    s
}

#[test]
fn schedule_running_60_and_idle_300() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.running = true;
    assert_eq!(r.advance(&mut s, 600), 10);
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    assert_eq!(r.advance(&mut s, 600), 2);
    assert!(!r.reqs[0].game_running);
}

#[test]
fn game_start_and_exit_sync_at_once() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.advance(&mut s, 20);
    r.running = true;
    assert_eq!(r.advance(&mut s, TICK), 1);
    assert!(r.last().game_running);
    r.running = false;
    assert_eq!(r.advance(&mut s, TICK), 1);
    assert!(!r.last().game_running);
}

#[test]
fn characters_first_then_only_on_change_and_stored_as_uploaded() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.snap = file_snap("1-1", &["Thrall"]);
    r.advance(&mut s, TICK);
    assert_eq!(r.reqs[0].characters.len(), 1);
    assert_eq!(st.snapshot().uploaded["WTF/A.lua"], "1-1");
    assert_eq!(st.snapshot().heard, START);
    r.advance(&mut s, 2 * IDLE_EVERY);
    assert!(r.reqs[1..].iter().all(|q| q.characters.is_empty()));
    r.snap = file_snap("2-2", &["Thrall", "Bank"]);
    assert_eq!(r.advance(&mut s, TICK), 1);
    assert_eq!(r.last().characters.len(), 2);
}

#[test]
fn an_unusable_file_is_not_uploaded_and_logged_once_per_rewrite() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.snap = bad_snap("1-1");
    r.advance(&mut s, 3 * TICK);
    assert!(r.reqs[0].characters.is_empty());
    assert!(st.snapshot().uploaded.is_empty());
    r.snap = bad_snap("2-2");
    r.advance(&mut s, 3 * TICK);
    assert_eq!(r.logs.iter().filter(|l| l.starts_with("cannot use")).count(), 2);
}

#[test]
fn one_failure_no_outage_three_failures_one_outage_kept_until_delivered() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.running = true;
    r.next = Box::new(|n, _| {
        if n == 2 {
            answer(Outcome::Unreachable, 503)
        } else {
            ok("", None)
        }
    });
    r.advance(&mut s, 300);
    assert!(r.reqs.iter().all(|q| q.outage.is_none()));

    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.running = true;
    r.next = Box::new(|n, _| {
        if (2..=4).contains(&n) {
            answer(Outcome::Unreachable, 0)
        } else {
            ok("", None)
        }
    });
    r.advance(&mut s, 360);
    // request 4 carries the outage and fails; request 5 carries the same and delivers it
    let froms: Vec<_> = r.reqs.iter().filter_map(|q| q.outage.as_ref()).collect();
    assert_eq!(froms.len(), 2);
    assert!(froms.iter().all(|o| o.from == format_utc(START + RUNNING_EVERY)));
    assert!(r.reqs[5..].iter().all(|q| q.outage.is_none()));
    assert!(r.logs.iter().any(|l| l.contains("reachable again after 3")));
}

fn retry_gaps(running: bool) -> Vec<i64> {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.running = running;
    r.next = Box::new(|_, _| answer(Outcome::Unreachable, 500));
    let mut times = Vec::new();
    for _ in 0..300 {
        if r.advance(&mut s, TICK) == 1 {
            times.push(r.now - TICK);
        }
    }
    times.windows(2).map(|w| w[1] - w[0]).collect()
}

#[test]
fn retry_30_then_slower_but_never_slower_than_normal() {
    let idle = retry_gaps(false);
    assert!(idle[..5].iter().all(|g| *g == RETRY_FAST), "{idle:?}");
    assert_eq!(idle[5], RETRY_SLOW);
    assert_eq!(retry_gaps(true)[5], RUNNING_EVERY);
}

#[test]
fn unauthorized_revokes_persists_and_ends_run() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.next = Box::new(|_, _| answer(Outcome::Unlinked, 401));
    let sleeper = crate::clock::SystemSleeper::new(crate::clock::CancelFlag::new());
    assert_eq!(s.run(&mut r, &sleeper), Ok(()));
    assert!(s.revoked() && st.snapshot().revoked);
    let mut again = Syncer::new(&st);
    assert!(again.revoked());
    assert_eq!(r.advance(&mut again, 600), 0);
}

#[test]
fn rejected_marks_uploaded_and_keeps_the_schedule() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.snap = file_snap("1-1", &["Thrall"]);
    r.next = Box::new(|_, _| answer(Outcome::Rejected, 400));
    r.advance(&mut s, 2 * IDLE_EVERY);
    assert_eq!(st.snapshot().uploaded["WTF/A.lua"], "1-1");
    assert_eq!(r.reqs.len(), 2);
    assert!(r.reqs[1].characters.is_empty());
    assert_eq!(st.snapshot().heard, START + IDLE_EVERY);
}

#[test]
fn throttle_waits_300_and_is_no_outage() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.running = true;
    r.next = Box::new(|n, _| {
        if n <= 3 {
            answer(Outcome::Throttled, 429)
        } else {
            ok("", None)
        }
    });
    assert_eq!(r.advance(&mut s, THROTTLE_WAIT - TICK), 1);
    r.advance(&mut s, 900);
    assert!(r.reqs.iter().all(|q| q.outage.is_none()));
    assert!(st.snapshot().heard > START + THROTTLE_WAIT);
}

#[test]
fn roster_etag_sent_only_while_the_file_holds_what_was_written() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    let roster = Roster {
        members: vec![RosterMember::default()],
    };
    r.next = Box::new(move |_, q| {
        if q.roster_etag == "e1" {
            ok("e1", None)
        } else {
            ok("e1", Some(roster.clone()))
        }
    });
    r.advance(&mut s, TICK);
    assert!(r.reqs[0].roster_etag.is_empty());
    assert_eq!((r.written, st.snapshot().roster_etag.as_str()), (1, "e1"));
    r.advance(&mut s, IDLE_EVERY);
    assert_eq!((r.last().roster_etag.as_str(), r.written), ("e1", 1));
    r.file_hash.clear(); // the file is gone
    r.advance(&mut s, IDLE_EVERY);
    assert_eq!((r.last().roster_etag.as_str(), r.written), ("", 2));
    r.file_hash = "a file we did not write".into();
    r.advance(&mut s, IDLE_EVERY);
    assert_eq!(r.last().roster_etag, "");
}

#[test]
fn a_failed_member_list_write_keeps_the_old_etag() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.write_fails = true;
    r.next = Box::new(|_, _| ok("e2", Some(Roster::default())));
    r.advance(&mut s, TICK);
    assert_eq!(st.snapshot().roster_etag, "");
    assert!(r.logs.iter().any(|l| l.contains("disk full")));
}

#[test]
fn a_wake_from_sleep_forgives_failures() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.running = true;
    r.advance(&mut s, 2 * TICK);
    r.now += 7200; // the PC slept
    r.next = Box::new(|_, _| answer(Outcome::Unreachable, 0));
    r.advance(&mut s, RESUME_GRACE);
    r.next = Box::new(|_, _| ok("", None));
    r.advance(&mut s, 300);
    assert!(r.reqs.iter().all(|q| q.outage.is_none()));
    assert!(!r.logs.iter().any(|l| l.contains("not reachable")));
}

/// `file_snap` with a list of `n` addons whose names serialise to 384 bytes each.
fn listed_snap(fp: &str, chars: &[&str], n: usize) -> Snapshot {
    let addon = Addon {
        name: "<".repeat(64),
        ..Addon::default()
    };
    Snapshot {
        addons: Some(vec![addon; n]),
        ..file_snap(fp, chars)
    }
}

#[test]
fn the_addon_list_goes_with_the_characters_and_only_with_them() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.snap = listed_snap("1-1", &["Thrall"], 2);
    r.advance(&mut s, 2 * IDLE_EVERY);
    assert_eq!(r.reqs[0].addons.as_ref().map(|a| a.list.len()), Some(2));
    assert!(r.reqs[1..].iter().all(|q| q.addons.is_none()));
    r.snap = listed_snap("2-2", &[], 2);
    assert_eq!(r.advance(&mut s, TICK), 1);
    assert_eq!(r.last().addons, None);
}

#[test]
fn a_list_that_would_make_the_body_too_large_is_left_out_and_logged() {
    let (_t, st) = store();
    let (mut s, mut r) = (Syncer::new(&st), Rig::new());
    r.snap = listed_snap("1-1", &["Thrall"], 400);
    r.advance(&mut s, TICK);
    assert_eq!(r.reqs[0].addons, None);
    assert_eq!(r.reqs[0].characters.len(), 1);
    assert!(r.logs.iter().any(|l| l.contains("addon list")), "{:?}", r.logs);
}
