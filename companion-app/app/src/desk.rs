//! What the window is asked while a link from the site is in progress (`docs/CONTRACT.md` §3.4):
//! one step at a time, and every answer from the page names the step it was given, so an answer
//! meant for an earlier step does nothing. No Tauri here, so it is tested alone.

use std::sync::Arc;

use forever_friends_core::clock::CancelFlag;
use forever_friends_core::connect::{self, Attempt, Failure, Link, Parsed};
use forever_friends_core::key::KeySource;
use serde::Serialize;

pub const RESTART: &str = "Restart the game once.";

#[derive(Default)]
enum Step {
    #[default]
    Idle,
    /// The question is open.
    Asking { link: Link, arrived: i64 },
    /// Connect was pressed; `stop` ends the attempt's wait.
    Busy { attempt: Arc<Attempt>, stop: CancelFlag },
    /// The hub could not be reached; Try again sends the same attempt.
    Retry { attempt: Arc<Attempt>, text: String },
    /// Linked, not yet confirmed: "Is that you?"
    Mine { origin: String, member: String },
}

#[derive(Default)]
pub struct Desk {
    step: Step,
    /// Goes up with every change of step, not when only the code is replaced.
    id: u64,
    pub notice: Option<String>,
    /// The cancel flag of a link set up by hand that is waiting; Connect ends it (check 7).
    pub hand: Option<CancelFlag>,
}

/// What the page is told. It never carries the code (check 8).
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Overlay {
    id: u64,
    step: &'static str,
    origin: String,
    member: String,
    note: Option<String>,
    notice: Option<String>,
}

/// What a thread that talks to the hub is handed; `id` goes back with its answer.
pub struct Go {
    pub id: u64,
    pub attempt: Arc<Attempt>,
    pub stop: CancelFlag,
}

impl Desk {
    fn to(&mut self, step: Step) {
        self.step = step;
        self.id += 1;
    }

    fn go(&mut self, attempt: Arc<Attempt>) -> Go {
        if let Some(hand) = self.hand.take() {
            hand.cancel();
        }
        let stop = CancelFlag::new();
        self.to(Step::Busy {
            attempt: attempt.clone(),
            stop: stop.clone(),
        });
        Go {
            id: self.id,
            attempt,
            stop,
        }
    }

    pub fn overlay(&self) -> Overlay {
        let (step, origin, member, note) = match &self.step {
            Step::Idle => ("", "", "", None),
            Step::Asking { link, .. } => ("question", link.origin.as_str(), "", None),
            Step::Busy { attempt, .. } => ("busy", attempt.origin(), "", None),
            Step::Retry { attempt, text } => ("retry", attempt.origin(), "", Some(text.clone())),
            Step::Mine { origin, member } => ("mine", origin.as_str(), member.as_str(), None),
        };
        Overlay {
            id: self.id,
            step,
            origin: origin.into(),
            member: member.into(),
            note,
            notice: self.notice.clone(),
        }
    }

    /// Check 4's ten minutes: a question or a Try again older than the code's life goes.
    pub fn expire(&mut self, now: i64) {
        let arrived = match &self.step {
            Step::Asking { arrived, .. } => *arrived,
            Step::Retry { attempt, .. } => attempt.arrived,
            _ => return,
        };
        if now.saturating_sub(arrived) > connect::LIFETIME_SECS {
            self.to(Step::Idle);
            self.notice = Some(connect::EXPIRED.into());
        }
    }

    /// A link arrived (`linked` is the rule-6 text when this PC is linked). True when the window
    /// should come forward; a dropped link brings nothing.
    pub fn intake(&mut self, parsed: Parsed, linked: Option<String>, now: i64) -> bool {
        self.expire(now);
        let free = matches!(self.step, Step::Idle | Step::Retry { .. });
        match parsed {
            Parsed::NotALink => false,
            Parsed::Link(new) => {
                if let Step::Asking { link, arrived } = &mut self.step
                    && link.origin == new.origin
                {
                    (*link, *arrived) = (new, now);
                } else if !free {
                    return false;
                } else if linked.is_some() {
                    self.notice = linked;
                } else {
                    // What an earlier link came to is over, except a device the member has to remove.
                    self.notice.take_if(|n| !n.ends_with(connect::NOT_FORGOTTEN));
                    self.to(Step::Asking {
                        link: new,
                        arrived: now,
                    });
                }
                true
            }
            Parsed::Invalid | Parsed::NeedsNewer if !free => false,
            Parsed::Invalid => self.say(connect::INVALID),
            Parsed::NeedsNewer => self.say(connect::NEEDS_NEWER),
        }
    }

    fn say(&mut self, text: &str) -> bool {
        self.notice = Some(text.into());
        true
    }

    /// Connect: the question becomes an attempt.
    pub fn connect(&mut self, id: u64, now: i64, keys: &dyn KeySource) -> Option<Go> {
        self.expire(now);
        let (link, arrived) = match &self.step {
            Step::Asking { link, arrived } if id == self.id => (link.clone(), *arrived),
            _ => return None,
        };
        match Attempt::new(keys, link, arrived) {
            Ok(attempt) => Some(self.go(Arc::new(attempt))),
            Err(e) => {
                self.to(Step::Idle);
                self.notice = Some(format!("This PC could not make a key for the link: {e}"));
                None
            }
        }
    }

    /// Try again: the same attempt, so the same key and code.
    pub fn try_again(&mut self, id: u64, now: i64) -> Option<Go> {
        self.expire(now);
        match &self.step {
            Step::Retry { attempt, .. } if id == self.id => {
                let attempt = attempt.clone();
                Some(self.go(attempt))
            }
            _ => None,
        }
    }

    /// The attempt's thread is done. False when the attempt was left meanwhile: the caller undoes
    /// whatever it stored. Of a left attempt only a device it could not undo is still said.
    pub fn finished(&mut self, id: u64, result: Result<String, Failure>) -> bool {
        let attempt = match &self.step {
            Step::Busy { attempt, .. } if id == self.id => attempt.clone(),
            _ => {
                if let Err(Failure::Retry(text) | Failure::Final(text)) = result
                    && text.ends_with(connect::NOT_FORGOTTEN)
                {
                    self.say(connect::NOT_FORGOTTEN);
                }
                return false;
            }
        };
        match result {
            Ok(member) => self.to(Step::Mine {
                origin: attempt.origin().into(),
                member,
            }),
            Err(Failure::Retry(text)) => self.to(Step::Retry { attempt, text }),
            Err(Failure::Final(text)) => {
                self.to(Step::Idle);
                self.notice = Some(text);
            }
            Err(Failure::Cancelled) => self.to(Step::Idle),
        }
        true
    }

    /// That's me: the member's name, once, and the question is over.
    pub fn mine(&mut self, id: u64) -> Option<String> {
        let member = match &self.step {
            Step::Mine { member, .. } if id == self.id => member.clone(),
            _ => return None,
        };
        self.to(Step::Idle);
        Some(member)
    }

    pub fn dismiss(&mut self, id: u64) {
        if id == self.id {
            self.notice = None;
        }
    }

    /// Cancel, Undo, Escape (`Some(id)`), the window going or the app quitting (`None`). True when
    /// an attempt was running or a link awaits its Undo: the caller cleans up.
    pub fn leave(&mut self, id: Option<u64>) -> bool {
        if id.is_some_and(|i| i != self.id) {
            return false;
        }
        let held = matches!(self.step, Step::Busy { .. } | Step::Mine { .. });
        if let Step::Busy { stop, .. } = &self.step {
            stop.cancel();
        }
        if !matches!(self.step, Step::Idle) {
            self.to(Step::Idle);
        }
        held
    }

    /// Quit: everything that waits is told to stop. True when something may still be writing.
    pub fn quit(&mut self) -> bool {
        let hand = self.hand.take().map(|h| h.cancel()).is_some();
        self.leave(None) | hand
    }

    /// A link set up by hand ended. On success a linked PC asks nothing, so an open question goes.
    pub fn hand_done(&mut self, ok: bool) {
        self.hand = None;
        if ok {
            if matches!(self.step, Step::Asking { .. } | Step::Retry { .. }) {
                self.to(Step::Idle);
            }
            self.notice = Some(RESTART.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forever_friends_core::key::{KeyError, SEED_LEN};

    const CODE: &str = "0123456789abcdef0123456789abcdef";
    const LATER: &str = "fedcba9876543210fedcba9876543210";

    struct Keys;
    impl KeySource for Keys {
        fn new_seed(&self) -> Result<[u8; SEED_LEN], KeyError> {
            Ok([7; SEED_LEN])
        }
    }

    fn link_with(host: &str, code: &str) -> Parsed {
        connect::parse(&[format!(
            "foreverfriends://connect?v=1&hub=https%3A%2F%2F{host}&code={code}"
        )])
    }

    fn link(host: &str) -> Parsed {
        link_with(host, CODE)
    }

    fn asking(host: &str) -> Desk {
        let mut d = Desk::default();
        assert!(d.intake(link(host), None, 100));
        d
    }

    fn connected(d: &mut Desk) -> Go {
        d.connect(d.id, 100, &Keys).expect("Connect starts an attempt")
    }

    /// A fresh desk whose attempt found the site unreachable.
    fn retrying(d: &mut Desk) -> Go {
        assert!(d.intake(link("one.example"), None, 100));
        let go = connected(d);
        assert!(d.finished(go.id, Err(Failure::Retry("Could not reach it.".into()))));
        go
    }

    fn step(d: &Desk) -> &'static str {
        d.overlay().step
    }

    #[test]
    fn a_link_asks_and_another_for_the_same_site_moves_the_clock_only() {
        let mut d = asking("one.example");
        let id = d.id;
        assert_eq!(
            (step(&d), d.overlay().origin.as_str()),
            ("question", "https://one.example")
        );
        assert!(d.intake(link_with("one.example", LATER), None, 500));
        assert_eq!((d.id, step(&d)), (id, "question"));
        d.expire(1000);
        assert_eq!(step(&d), "question", "the newer link restarted the ten minutes");
        d.expire(1101);
        assert_eq!(step(&d), "");
    }

    #[test]
    fn a_link_for_another_site_or_during_a_connection_is_dropped_whole() {
        let mut d = asking("one.example");
        let id = d.id;
        assert!(!d.intake(link("two.example"), None, 101));
        assert!(!d.intake(connect::parse(&["foreverfriends://x".into()]), None, 101));
        assert_eq!(
            (d.id, d.overlay().origin.as_str(), d.notice.as_deref()),
            (id, "https://one.example", None)
        );
        let go = connected(&mut d);
        for parsed in [
            link("one.example"),
            link("two.example"),
            Parsed::Invalid,
            Parsed::NeedsNewer,
        ] {
            assert!(!d.intake(parsed, Some("linked".into()), 101));
        }
        assert_eq!((step(&d), d.id, d.notice.as_deref()), ("busy", go.id, None));
        assert!(d.finished(go.id, Ok("Anna".into())));
        assert!(!d.intake(link("one.example"), None, 101));
        assert_eq!((step(&d), d.id, d.notice.as_deref()), ("mine", go.id + 1, None));
    }

    #[test]
    fn a_linked_pc_asks_nothing_and_says_why() {
        let mut d = Desk::default();
        assert!(d.intake(link("one.example"), Some("This PC is already connected.".into()), 100));
        assert_eq!(
            (step(&d), d.notice.as_deref()),
            ("", Some("This PC is already connected."))
        );
        let mut d = Desk::default();
        retrying(&mut d);
        let id = d.id;
        assert!(d.intake(link("one.example"), Some("Linked.".into()), 100));
        assert_eq!((step(&d), d.id, d.notice.as_deref()), ("retry", id, Some("Linked.")));
    }

    #[test]
    fn refused_links_say_so_only_when_nothing_is_in_progress() {
        for (parsed, text) in [
            (Parsed::Invalid, connect::INVALID),
            (Parsed::NeedsNewer, connect::NEEDS_NEWER),
        ] {
            let mut d = Desk::default();
            assert!(d.intake(parsed.clone(), None, 100));
            assert_eq!(d.notice.as_deref(), Some(text));
            let mut d = Desk::default();
            retrying(&mut d);
            assert!(d.intake(parsed.clone(), None, 100));
            assert_eq!((step(&d), d.notice.as_deref()), ("retry", Some(text)));
            let mut d = asking("one.example");
            assert!(!d.intake(parsed, None, 100));
            assert_eq!(d.notice, None);
        }
    }

    #[test]
    fn a_new_link_asks_afresh_after_could_not_reach() {
        let mut d = Desk::default();
        retrying(&mut d);
        assert!(d.intake(link("two.example"), None, 100));
        assert_eq!(
            (step(&d), d.overlay().origin.as_str()),
            ("question", "https://two.example")
        );
    }

    #[test]
    fn connect_ends_a_link_by_hand_and_a_by_hand_success_ends_the_question() {
        let mut d = asking("one.example");
        let hand = CancelFlag::new();
        d.hand = Some(hand.clone());
        connected(&mut d);
        assert!(hand.is_cancelled() && d.hand.is_none());
        let mut d = asking("one.example");
        d.hand = Some(CancelFlag::new());
        d.hand_done(true);
        assert_eq!((step(&d), d.notice.as_deref()), ("", Some(RESTART)));
        let mut d = asking("one.example");
        d.hand_done(false);
        assert_eq!((step(&d), d.notice.as_deref()), ("question", None));
    }

    #[test]
    fn an_answer_for_an_earlier_step_does_nothing() {
        let mut d = Desk::default();
        let old = retrying(&mut d).id + 1;
        assert!(d.intake(link("two.example"), None, 100));
        assert!(d.try_again(old, 100).is_none() && d.connect(old, 100, &Keys).is_none());
        assert!(d.mine(old).is_none() && !d.leave(Some(old)));
        assert_eq!(
            (step(&d), d.overlay().origin.as_str()),
            ("question", "https://two.example")
        );
        let go = connected(&mut d);
        assert!(d.finished(go.id, Err(Failure::Retry("Could not reach.".into()))));
        assert!(d.try_again(old, 100).is_none(), "the Retry on screen is another one");
        assert!(d.try_again(d.id, 100).is_some());
        d.notice = Some("x".into());
        d.dismiss(old);
        assert!(d.notice.is_some());
    }

    #[test]
    fn each_answer_acts_on_its_own_step_only() {
        let mut d = asking("one.example");
        let id = d.id;
        assert!(d.try_again(id, 100).is_none() && d.mine(id).is_none());
        let go = connected(&mut d);
        assert!(d.connect(go.id, 100, &Keys).is_none() && d.try_again(go.id, 100).is_none());
        assert!(d.mine(go.id).is_none());
        assert!(d.finished(go.id, Ok("Anna".into())));
        assert!(d.mine(go.id).is_none(), "the id of the step before");
        assert_eq!(d.mine(d.id).as_deref(), Some("Anna"));
    }

    #[test]
    fn try_again_sends_the_same_attempt() {
        let mut d = asking("one.example");
        let first = connected(&mut d);
        assert!(d.finished(first.id, Err(Failure::Retry("Could not reach one.example.".into()))));
        assert_eq!(d.overlay().note.as_deref(), Some("Could not reach one.example."));
        let again = d.try_again(d.id, 100).expect("Retry goes again");
        assert!(Arc::ptr_eq(&first.attempt, &again.attempt) && again.id > first.id);
    }

    #[test]
    fn a_question_and_a_try_again_expire_ten_minutes_after_the_link_came() {
        let mut d = asking("one.example");
        d.expire(700);
        assert_eq!(step(&d), "question");
        d.expire(701);
        assert_eq!((step(&d), d.notice.as_deref()), ("", Some(connect::EXPIRED)));
        let mut d = Desk::default();
        retrying(&mut d);
        assert!(d.try_again(d.id, 701).is_none());
        assert_eq!((step(&d), d.notice.as_deref()), ("", Some(connect::EXPIRED)));
        let mut d = asking("one.example");
        let go = connected(&mut d);
        d.expire(9999);
        assert_eq!(step(&d), "busy");
        assert!(d.finished(go.id, Ok("Anna".into())));
        d.expire(9999);
        assert_eq!(step(&d), "mine");
    }

    #[test]
    fn leaving_a_running_attempt_stops_it_and_its_answer_is_known_as_left() {
        let mut d = asking("one.example");
        let go = connected(&mut d);
        assert!(d.leave(Some(go.id)));
        assert!(go.stop.is_cancelled());
        assert!(!d.finished(go.id, Ok("Anna".into())));
        assert_eq!(step(&d), "");
        assert!(d.intake(link("one.example"), None, 100));
        let next = connected(&mut d);
        assert!(
            !d.finished(go.id, Err(Failure::Final("old".into()))),
            "the old answer is not this attempt's"
        );
        assert_eq!((step(&d), d.id, d.notice.as_deref()), ("busy", next.id, None));
        // a device the left attempt could not undo is the member's to remove: that is said
        assert!(!d.finished(go.id, Err(Failure::Final(connect::NOT_FORGOTTEN.into()))));
        assert_eq!((step(&d), d.notice.as_deref()), ("busy", Some(connect::NOT_FORGOTTEN)));
    }

    #[test]
    fn a_new_question_takes_down_what_the_last_link_came_to() {
        for (old, stays) in [(connect::EXPIRED, false), (connect::NOT_FORGOTTEN, true)] {
            let mut d = Desk::default();
            d.say(old);
            assert!(d.intake(link("one.example"), None, 100));
            assert_eq!((step(&d), d.notice.is_some()), ("question", stays), "{old}");
        }
    }

    #[test]
    fn what_ends_an_attempt_decides_what_comes_next() {
        let mut d = asking("one.example");
        let go = connected(&mut d);
        assert!(d.finished(go.id, Err(Failure::Final("Too many tries.".into()))));
        assert_eq!((step(&d), d.notice.as_deref()), ("", Some("Too many tries.")));
        let mut d = asking("one.example");
        let go = connected(&mut d);
        assert!(d.finished(go.id, Ok("Anna".into())));
        assert_eq!(
            (d.overlay().member.as_str(), d.mine(d.id).as_deref()),
            ("Anna", Some("Anna"))
        );
        assert_eq!(step(&d), "");
    }

    #[test]
    fn leaving_or_quitting_says_whether_something_must_be_undone() {
        let mut d = asking("one.example");
        assert!(!d.leave(None));
        let mut d = asking("one.example");
        let go = connected(&mut d);
        assert!(d.finished(go.id, Ok("Anna".into())));
        assert!(d.leave(Some(d.id)));
        assert!(!d.quit());
        d.hand = Some(CancelFlag::new());
        assert!(d.quit() && d.hand.is_none());
    }

    #[test]
    fn the_overlay_never_holds_the_code() {
        let mut d = asking("one.example");
        let mut seen = vec![serde_json::to_string(&d.overlay()).expect("serialises")];
        assert!(d.intake(link_with("one.example", LATER), None, 101));
        let go = connected(&mut d);
        seen.push(serde_json::to_string(&d.overlay()).expect("serialises"));
        assert!(d.finished(go.id, Err(Failure::Retry("Could not reach.".into()))));
        seen.push(serde_json::to_string(&d.overlay()).expect("serialises"));
        let go = d.try_again(d.id, 101).expect("again");
        assert!(d.finished(go.id, Ok("Anna".into())));
        seen.push(serde_json::to_string(&d.overlay()).expect("serialises"));
        d.leave(None);
        seen.push(serde_json::to_string(&d.overlay()).expect("serialises"));
        assert!(seen[0].contains("question") && seen[3].contains("Anna"));
        for json in seen {
            assert!(!json.contains(CODE) && !json.contains(LATER), "{json}");
        }
    }
}
