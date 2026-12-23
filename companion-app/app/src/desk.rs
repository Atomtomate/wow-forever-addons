//! What the window is asked while a link from the site is in progress (`docs/CONTRACT.md` §3.4):
//! one step at a time, and every answer from the page names the step it was given, so an answer
//! meant for an earlier step does nothing. No Tauri here, so it is tested alone.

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
    Busy { origin: String, stop: CancelFlag },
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
#[derive(Clone, Debug, Serialize)]
pub struct Overlay {
    id: u64,
    step: &'static str,
    origin: String,
    member: String,
    notice: Option<String>,
}

/// What a thread that talks to the hub is handed; `id` goes back with its answer.
pub struct Go {
    pub id: u64,
    pub attempt: Attempt,
    pub stop: CancelFlag,
}

impl Desk {
    fn to(&mut self, step: Step) {
        self.step = step;
        self.id += 1;
    }

    pub fn overlay(&self) -> Overlay {
        let (step, origin, member) = match &self.step {
            Step::Idle => ("", "", ""),
            Step::Asking { link, .. } => ("question", link.origin.as_str(), ""),
            Step::Busy { origin, .. } => ("busy", origin.as_str(), ""),
            Step::Mine { origin, member } => ("mine", origin.as_str(), member.as_str()),
        };
        Overlay {
            id: self.id,
            step,
            origin: origin.into(),
            member: member.into(),
            notice: self.notice.clone(),
        }
    }

    /// Whether a link is in progress, from the site or by hand.
    pub fn in_progress(&self) -> bool {
        !matches!(self.step, Step::Idle) || self.hand.is_some()
    }

    /// Check 4's ten minutes: a question older than the code's life goes.
    pub fn expire(&mut self, now: i64) {
        let arrived = match &self.step {
            Step::Asking { arrived, .. } => *arrived,
            _ => return,
        };
        if now.saturating_sub(arrived) > connect::LIFETIME_SECS {
            self.to(Step::Idle);
            self.notice = Some(connect::EXPIRED.into());
        }
    }

    /// A link arrived (`linked` is the rule-6 text when this PC is linked). True when the window
    /// should come forward.
    pub fn intake(&mut self, parsed: Parsed, linked: Option<String>, now: i64) -> bool {
        self.expire(now);
        let free = matches!(self.step, Step::Idle);
        match parsed {
            Parsed::NotALink => false,
            Parsed::Link(new) => {
                if let Step::Asking { link, arrived } = &mut self.step
                    && link.origin == new.origin
                {
                    (*link, *arrived) = (new, now);
                } else if !free {
                    // Dropped, but "Is that you?" comes forward: it is what the member has to answer.
                    return matches!(self.step, Step::Mine { .. });
                } else if linked.is_some() {
                    self.notice = linked;
                } else {
                    self.notice = None;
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
        let link = match &self.step {
            Step::Asking { link, .. } if id == self.id => link.clone(),
            _ => return None,
        };
        match Attempt::new(keys, link) {
            Ok(attempt) => {
                if let Some(hand) = self.hand.take() {
                    hand.cancel();
                }
                let stop = CancelFlag::new();
                self.to(Step::Busy {
                    origin: attempt.origin().into(),
                    stop: stop.clone(),
                });
                Some(Go {
                    id: self.id,
                    attempt,
                    stop,
                })
            }
            Err(e) => {
                self.to(Step::Idle);
                self.notice = Some(format!("This PC could not make a key for the link: {e}"));
                None
            }
        }
    }

    /// The attempt's thread is done. False when the attempt was left meanwhile: the caller undoes
    /// whatever it stored. Of a left attempt only a device it could not undo is still said.
    pub fn finished(&mut self, id: u64, result: Result<String, Failure>) -> bool {
        let origin = match &self.step {
            Step::Busy { origin, .. } if id == self.id => origin.clone(),
            _ => {
                if let Err(Failure::Final(text)) = result
                    && text.ends_with(connect::NOT_FORGOTTEN)
                {
                    self.say(connect::NOT_FORGOTTEN);
                }
                return false;
            }
        };
        self.notice = None;
        match result {
            Ok(member) => self.to(Step::Mine { origin, member }),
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

    /// Cancel, Undo, Escape (`Some(id)`) or the window going (`None`). True when a link awaits its
    /// Undo: the caller cleans up. A running attempt is stopped and cleans up after itself.
    pub fn leave(&mut self, id: Option<u64>) -> bool {
        if id.is_some_and(|i| i != self.id) {
            return false;
        }
        let held = matches!(self.step, Step::Mine { .. });
        if let Step::Busy { stop, .. } = &self.step {
            stop.cancel();
        }
        if !matches!(self.step, Step::Idle) {
            self.to(Step::Idle);
        }
        held
    }

    /// A link set up by hand ended. On success a linked PC asks nothing, so an open question goes.
    pub fn hand_done(&mut self, ok: bool) {
        self.hand = None;
        if ok {
            if matches!(self.step, Step::Asking { .. }) {
                self.to(Step::Idle);
            }
            self.notice = Some(RESTART.into());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forever_friends_core::config::ConfigDir;
    use forever_friends_core::fake_hub::FakeHub;
    use forever_friends_core::key::{KeyError, SEED_LEN};
    use forever_friends_core::link::Env;

    const CODE: &str = "0123456789abcdef0123456789abcdef";
    const LATER: &str = "fedcba9876543210fedcba9876543210";
    const ONE: &str = "https://one.example";
    const TWO: &str = "https://two.example";
    const LINKED: &str = "This PC is already connected.";

    struct Keys;
    impl KeySource for Keys {
        fn new_seed(&self) -> Result<[u8; SEED_LEN], KeyError> {
            Ok([7; SEED_LEN])
        }
    }

    fn link_with(host: &str, code: &str) -> Parsed {
        connect::parse(&[format!(
            "foreverfriends://connect?v=1&hub=https%3A%2F%2F{host}.example&code={code}"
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

    fn step(d: &Desk) -> &'static str {
        d.overlay().step
    }

    fn json(d: &Desk) -> String {
        serde_json::to_string(&d.overlay()).expect("serialises")
    }

    /// What happens to a desk, in order; at second 100 unless it says otherwise.
    #[derive(Clone)]
    enum Ev {
        Link(&'static str),
        /// A link for the same site with another code, at this second.
        Newer(&'static str, i64),
        /// A link for a PC that is linked already (rule 6's text goes with it).
        Linked(&'static str),
        Invalid,
        NeedsNewer,
        /// Something that is not a link of ours.
        Other,
        Connect,
        /// The attempt's answer: the member's name, a text that ends it, or its being cancelled.
        Won(&'static str),
        Fail(&'static str),
        Cancelled,
        Mine,
        Expire(i64),
        Hand(bool),
        Say(&'static str),
    }
    use Ev::*;

    /// The desk after the events, and what the last one answered.
    fn play(events: &[Ev]) -> (Desk, bool) {
        let (mut d, mut go, mut last) = (Desk::default(), None::<Go>, false);
        for ev in events.iter().cloned() {
            let id = go.as_ref().map_or(0, |g| g.id);
            last = match ev {
                Link(host) => d.intake(link(host), None, 100),
                Newer(host, at) => d.intake(link_with(host, LATER), None, at),
                Linked(host) => d.intake(link(host), Some(LINKED.into()), 100),
                Invalid => d.intake(Parsed::Invalid, None, 100),
                NeedsNewer => d.intake(Parsed::NeedsNewer, None, 100),
                Other => d.intake(connect::parse(&["foreverfriends://x".into()]), None, 100),
                Connect => {
                    go = d.connect(d.id, 100, &Keys);
                    go.is_some()
                }
                Won(member) => d.finished(id, Ok(member.into())),
                Fail(text) => d.finished(id, Err(Failure::Final(text.into()))),
                Cancelled => d.finished(id, Err(Failure::Cancelled)),
                Mine => d.mine(d.id).is_some(),
                Expire(now) => {
                    d.expire(now);
                    false
                }
                Hand(ok) => {
                    d.hand_done(ok);
                    false
                }
                Say(text) => d.say(text),
            };
        }
        (d, last)
    }

    #[test]
    fn events_leave_the_desk_in_the_step_the_rules_name() {
        const ASK: &str = "question";
        const EXPIRED: &str = connect::EXPIRED;
        const FORGET: &str = connect::NOT_FORGOTTEN;
        let rows = [
            // a link asks; another site, or one that is not ours, is dropped
            (&[Link("one")][..], true, ASK, ONE, ""),
            (&[Link("one"), Link("two")], false, ASK, ONE, ""),
            (&[Link("one"), Other], false, ASK, ONE, ""),
            // the same site again restarts the ten minutes; they end one second after the 600th
            (&[Link("one"), Newer("one", 500), Expire(1100)], false, ASK, ONE, ""),
            (&[Link("one"), Newer("one", 500), Expire(1101)], false, "", "", EXPIRED),
            // during a connection and before That's me every link is dropped, and nothing runs out;
            // at Is that you the window comes forward
            (
                &[Link("one"), Connect, Linked("one"), Link("two")],
                false,
                "busy",
                ONE,
                "",
            ),
            (&[Link("one"), Connect, Invalid, NeedsNewer], false, "busy", ONE, ""),
            (&[Link("one"), Connect, Expire(9999)], false, "busy", ONE, ""),
            (&[Link("one"), Connect, Won("Anna"), Link("two")], true, "mine", ONE, ""),
            (
                &[Link("one"), Connect, Won("Anna"), Expire(9999)],
                false,
                "mine",
                ONE,
                "",
            ),
            // a linked PC asks nothing and says why; a link nobody can read says so, but not while asking
            (&[Linked("one")], true, "", "", LINKED),
            (&[Invalid], true, "", "", connect::INVALID),
            (&[NeedsNewer], true, "", "", connect::NEEDS_NEWER),
            (&[Link("one"), Invalid], false, ASK, ONE, ""),
            (&[Link("one"), NeedsNewer], false, ASK, ONE, ""),
            // a failed attempt ends with its text, a cancelled one without a word; the next link asks afresh
            (&[Link("one"), Connect, Fail("Too many.")], true, "", "", "Too many."),
            (&[Link("one"), Connect, Cancelled], true, "", "", ""),
            (
                &[Link("one"), Connect, Fail("Too many."), Link("two")],
                true,
                ASK,
                TWO,
                "",
            ),
            // an old notice goes with a new question, one that comes during it with the attempt's end:
            // a PC left on the site is replaced by the one that is linked now
            (&[Say(EXPIRED), Link("one")], true, ASK, ONE, ""),
            (
                &[Link("one"), Say(FORGET), Connect, Fail("Gone.")],
                true,
                "",
                "",
                "Gone.",
            ),
            (&[Link("one"), Say(FORGET), Connect, Won("Anna")], true, "mine", ONE, ""),
            // success asks Is that you; That's me ends the question
            (&[Link("one"), Connect, Won("Anna")], true, "mine", ONE, ""),
            (&[Link("one"), Connect, Won("Anna"), Mine], true, "", "", ""),
            // a link by hand that worked ends the question, one that failed leaves it
            (&[Link("one"), Hand(true)], false, "", "", RESTART),
            (&[Link("one"), Hand(false)], false, ASK, ONE, ""),
        ];
        for (n, (events, last, step, origin, notice)) in rows.into_iter().enumerate() {
            let (d, got) = play(events);
            let seen = (got, d.overlay().step, d.overlay().origin, d.notice.unwrap_or_default());
            assert_eq!(seen, (last, step, origin.into(), notice.into()), "row {n}");
        }
    }

    #[test]
    fn connect_sends_the_newest_code_of_the_same_site() {
        let mut d = asking("one");
        assert!(d.intake(link_with("one", LATER), None, 101));
        let go = connected(&mut d);
        let hub = FakeHub::new();
        hub.mint_code(LATER, "Anna"); // the only code this hub takes
        let tmp = tempfile::tempdir().expect("temp dir");
        let got = crate::link_in::with_env(1, &go.stop, |env| {
            let env = Env {
                transport: &hub,
                ..*env
            };
            connect::redeem(&env, &ConfigDir::new(tmp.path()), &go.attempt, "PC")
        });
        assert_eq!(got, Ok("Anna".into()));
    }

    #[test]
    fn connect_ends_a_link_by_hand() {
        let mut d = asking("one");
        let hand = CancelFlag::new();
        d.hand = Some(hand.clone());
        connected(&mut d);
        assert!(hand.is_cancelled() && d.hand.is_none());
    }

    #[test]
    fn a_question_and_a_link_by_hand_are_both_in_progress() {
        let mut d = Desk::default();
        assert!(!d.in_progress());
        d.hand = Some(CancelFlag::new());
        assert!(d.in_progress());
        assert!(asking("one").in_progress());
    }

    #[test]
    fn an_answer_for_an_earlier_step_does_nothing() {
        let mut d = asking("one");
        let left = d.id;
        d.leave(Some(left));
        assert!(d.intake(link("two"), None, 100));
        assert!(
            d.connect(left, 100, &Keys).is_none(),
            "a Connect for the question that was left"
        );
        assert_eq!((step(&d), d.overlay().origin.as_str()), ("question", TWO));
        let mut d = asking("one");
        let question = d.id;
        assert!(
            d.intake(link_with("one", LATER), None, 101) && d.id == question,
            "the same question"
        );
        assert!(d.mine(question).is_none(), "That's me is for Is that you");
        let go = connected(&mut d);
        assert!(d.connect(question, 100, &Keys).is_none() && d.connect(go.id, 100, &Keys).is_none());
        assert!(d.finished(go.id, Ok("Anna".into())));
        let me = d.id;
        assert!(d.mine(question).is_none() && d.mine(go.id).is_none() && !d.leave(Some(question)));
        d.notice = Some("x".into());
        d.dismiss(question);
        assert_eq!((step(&d), d.notice.as_deref()), ("mine", Some("x")));
        d.dismiss(me);
        assert_eq!(d.notice, None);
        assert_eq!(d.mine(me).as_deref(), Some("Anna"));
        assert!(d.mine(me).is_none(), "once");
    }

    #[test]
    fn leaving_says_whether_something_must_be_undone() {
        let mut d = asking("one");
        assert!(!d.leave(None) && step(&d).is_empty());
        let mut d = asking("one");
        let go = connected(&mut d);
        assert!(d.finished(go.id, Ok("Anna".into())));
        assert!(d.leave(Some(d.id)) && step(&d).is_empty());
    }

    #[test]
    fn leaving_a_running_attempt_stops_it_and_its_answer_is_known_as_left() {
        let mut d = asking("one");
        let go = connected(&mut d);
        assert!(!d.leave(Some(go.id)), "the attempt cleans up after itself");
        assert!(go.stop.is_cancelled());
        assert!(!d.finished(go.id, Ok("Anna".into())));
        assert_eq!(step(&d), "");
        assert!(d.intake(link("one"), None, 100));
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
    fn the_overlay_never_holds_the_code() {
        let mut d = asking("one");
        let mut seen = vec![json(&d)];
        assert!(d.intake(link_with("one", LATER), None, 101));
        let go = connected(&mut d);
        seen.push(json(&d));
        assert!(d.finished(go.id, Ok("Anna".into())));
        seen.push(json(&d));
        d.leave(None);
        seen.push(json(&d));
        assert!(seen[0].contains("question") && seen[2].contains("Anna"));
        for json in seen {
            assert!(!json.contains(CODE) && !json.contains(LATER), "{json}");
        }
    }
}
