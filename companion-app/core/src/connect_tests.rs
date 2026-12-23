//! Against the fake hub; nothing sleeps.
use super::*;
use crate::clock::Clock;
use crate::config::ConfigDir;
use crate::fake_hub::{FakeClock, FakeHub, FakeSleeper, FixedKeys};
use crate::gamefind::{ProcessFacts, ProcessSource};
use crate::transport::{Request, Response, Transport, TransportError};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

const CODE: &str = "4f0c9e2a7b1d83e65a0f9c7d2e4b6a18";
const HUB: &str = "https://friends.example.org";

fn link_to(hub: &str) -> String {
    format!("foreverfriends://connect?v=1&hub={hub}&code={CODE}")
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| (*s).to_owned()).collect()
}

fn origin_of(link: &str) -> Option<String> {
    match parse(&args(&[link])) {
        Parsed::Link(l) => Some(l.origin),
        _ => None,
    }
}

#[test]
fn refused_links_with_their_reasons() {
    let good = link_to("https%3A%2F%2Ffriends.example.org");
    let rows: Vec<(String, &str)> = vec![
        (format!("{good}&x={}", "a".repeat(500)), "longer than 512 bytes"),
        (good.replace("://", ":"), "no //"),
        (good.replace("foreverfriends:", "foreverfriends:/"), "three slashes"),
        (good.replace("connect?", "disconnect?"), "action"),
        (good.replace("//connect", "//me@connect"), "user"),
        (good.replace("connect?", "connect:80?"), "port"),
        (good.replace("connect?", "connect/x?"), "path"),
        (format!("{good}#x"), "fragment"),
        (format!("{good}#"), "empty fragment"),
        (good.replace("v=1&", ""), "v missing"),
        (good.replace("v=1", "v=1&v=1"), "v twice"),
        (
            good.replace("hub=https%3A%2F%2Ffriends.example.org&", ""),
            "hub missing",
        ),
        (format!("{good}&hub=https%3A%2F%2Fa.example"), "hub twice"),
        (good.replace(&format!("&code={CODE}"), ""), "code missing"),
        (format!("{good}&code={CODE}"), "code twice"),
        (good.replace(CODE, &CODE[..31]), "code short"),
        (good.replace(CODE, &CODE.to_uppercase()), "code upper case"),
        (good.replace("connect?", "connect"), "no query"),
        (good.replace("&code", "&co de"), "space in the link"),
    ];
    for (l, why) in &rows {
        assert!(matches!(parse(&args(&[l])), Parsed::Invalid), "{why}: {l}");
    }
    let hubs = [
        ("http%3A%2F%2Ffriends.example.org", "http"),
        ("http%3A%2F%2F127.0.0.1%3A3000", "http on loopback, in any build"),
        ("https%3A%2F%2F127.0.0.1", "IPv4"),
        ("https%3A%2F%2F2130706433", "IPv4 as one number"),
        ("https%3A%2F%2F0x7f.1", "IPv4 in hex"),
        ("https%3A%2F%2F%5B%3A%3A1%5D", "IPv6"),
        ("https%3A%2F%2Flocalhost", "localhost"),
        ("https%3A%2F%2FLOCALHOST", "LOCALHOST"),
        ("https%3A%2F%2Flocalhost.", "localhost."),
        ("https%3A%2F%2Fa%40friends.example.org", "user part"),
        ("https%3A%2F%2Ffriends.example.org%5C", "backslash"),
        ("https%3A%2F%2Ffriends.example.org%2Fx", "path"),
        ("https%3A%2F%2Ffriends.example.org%2F", "trailing slash"),
        ("https%3A%2F%2Ffriends.example.org%23", "trailing #"),
        ("https%3A%2F%2Ffriends.example.org%3Fa", "query"),
        ("https%3A%2F%2Ffriends.example.org%20", "space"),
        ("https%3A%2F%2Ffriends%01.example.org", "control character"),
        ("https%3A%2F%2Ffriends_x.example.org", "underscore"),
        ("https%3A%2F%2Fa..example.org", "empty label"),
        ("https%3A%2F%2F", "no host"),
        ("friends.example.org", "no scheme"),
    ];
    for (h, why) in hubs {
        assert!(matches!(parse(&args(&[&link_to(h)])), Parsed::Invalid), "{why}: {h}");
    }
}

#[test]
fn accepted_links_show_the_origin_that_will_be_used() {
    let rows = [
        ("HTTPS%3A%2F%2FFRIENDS.Example.ORG", HUB),
        ("https%3A%2F%2Ffriends.example.org.", HUB),
        ("https%3A%2F%2Ffriends.example.org%3A443", HUB),
        (
            "https%3A%2F%2Ffriends.example.org%3A8443",
            "https://friends.example.org:8443",
        ),
        ("https%3A%2F%2Fb%C3%BCcher.example", "https://xn--bcher-kva.example"),
    ];
    for (h, want) in rows {
        assert_eq!(origin_of(&link_to(h)).as_deref(), Some(want), "{h}");
    }
    let good = link_to("https%3A%2F%2Ffriends.example.org");
    assert_eq!(origin_of(&format!("{good}&utm=x")).as_deref(), Some(HUB));
    assert_eq!(origin_of(&good.replace("connect?", "connect/?")).as_deref(), Some(HUB));
    assert_eq!(
        origin_of(&good.replace("foreverfriends", "ForeverFriends")).as_deref(),
        Some(HUB)
    );
}

#[test]
fn a_link_is_taken_only_as_the_single_argument() {
    let good = link_to("https%3A%2F%2Ffriends.example.org");
    assert!(matches!(parse(&args(&[])), Parsed::NotALink));
    assert!(matches!(parse(&args(&["--minimized"])), Parsed::NotALink));
    for a in [&[&good[..], "--x"][..], &["--x", &good[..]], &[&good[..], &good[..]]] {
        assert!(matches!(parse(&args(a)), Parsed::Invalid), "{a:?}");
    }
    // a newer shape is told so before its hub and code are judged
    let newer = "foreverfriends://connect?v=2&hub=garbage&code=x";
    assert!(matches!(parse(&args(&[newer])), Parsed::NeedsNewer));
    assert!(matches!(
        parse(&args(&[&good.replace("v=1", "v=01")])),
        Parsed::NeedsNewer
    ));
}

#[test]
fn the_code_is_in_no_debug_output() {
    let Parsed::Link(l) = parse(&args(&[&link_to("https%3A%2F%2Ffriends.example.org")])) else {
        panic!("a link");
    };
    let at = Attempt::new(&FixedKeys([7; 32]), l.clone(), 5).expect("attempt");
    let shown = format!("{l:?} {:?} {at:?}", l.code);
    assert!(!shown.contains(&CODE[..8]), "{shown}");
}

struct Rig {
    hub: Arc<FakeHub>,
    tmp: tempfile::TempDir,
    dir: ConfigDir,
    clock: Arc<FakeClock>,
    sleeper: Arc<FakeSleeper>,
    keys: FixedKeys,
}

impl Rig {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("temp dir");
        let clock = Arc::new(FakeClock::new(1_000_000));
        let hub = Arc::new(FakeHub::new());
        hub.mint_code(CODE, "Anna");
        Self {
            dir: ConfigDir::new(tmp.path().join("cfg")),
            sleeper: Arc::new(FakeSleeper::new(clock.clone())),
            keys: FixedKeys([3; 32]),
            hub,
            tmp,
            clock,
        }
    }
    fn env_with<'a>(&'a self, transport: &'a dyn Transport) -> link::Env<'a> {
        link::Env {
            transport,
            user_agent: "ForeverFriendsCompanion/test",
            clock: &*self.clock,
            sleeper: &*self.sleeper,
            keys: &self.keys,
        }
    }
    fn env(&self) -> link::Env<'_> {
        self.env_with(&*self.hub)
    }
    fn attempt(&self) -> Attempt {
        let link = Link {
            origin: HUB.to_owned(),
            code: Code(CODE.to_owned()),
        };
        Attempt::new(&self.keys, link, self.clock.now_unix()).expect("attempt")
    }
    fn redeem(&self) -> Result<String, Failure> {
        redeem(&self.env(), &self.dir, &self.attempt(), "PC")
    }
    fn game(&self) -> String {
        let g = self.tmp.path().join("_forever_");
        std::fs::create_dir_all(g.join("Interface")).expect("interface");
        std::fs::create_dir_all(g.join("WTF")).expect("wtf");
        g.to_string_lossy().into_owned()
    }
    fn files(&self) -> Vec<String> {
        std::fs::read_dir(self.tmp.path().join("cfg"))
            .map(|d| {
                d.flatten()
                    .map(|e| e.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }
}

fn answer_with(rig: &Rig, path: &'static str, status: u16, body: &'static str) {
    rig.hub
        .set_override(Some(Box::new(move |p| (p == path).then(|| (status, body.to_owned())))));
}

const LINK: &str = "/api/companion/link";
const STATUS: &str = "/api/companion/link/status";
const UNLINK: &str = "/api/companion/unlink";

#[test]
fn every_row_of_the_answers_table() {
    let rows: [(u16, &str, Failure); 9] = [
        (
            400,
            r#"{"ok":false,"error":"bad\u0007 key"}"#,
            Failure::Final("bad key".into()),
        ),
        (
            400,
            r#"{"ok":false}"#,
            Failure::Final("The site refused this PC.".into()),
        ),
        (410, r#"{"ok":false,"error":"gone"}"#, Failure::Final(EXPIRED.into())),
        (
            429,
            "{}",
            Failure::Final("Too many tries from this network; try again in a few minutes.".into()),
        ),
        (401, "{}", Failure::Retry(format!("Could not reach {HUB}."))),
        (413, "{}", Failure::Retry(format!("Could not reach {HUB}."))),
        (500, "{}", Failure::Retry(format!("Could not reach {HUB}."))),
        (
            200,
            r#"{"ok":true,"device":"0123456789abcdef"}"#,
            Failure::Retry(format!("Could not reach {HUB}.")),
        ),
        (200, "<html>", Failure::Retry(format!("Could not reach {HUB}."))),
    ];
    for (status, body, want) in rows {
        let rig = Rig::new();
        answer_with(&rig, LINK, status, body);
        assert_eq!(rig.redeem().expect_err("fails"), want, "{status} {body}");
        assert!(rig.files().is_empty(), "{status}: nothing stored");
        assert_eq!(rig.hub.count(STATUS), 0, "{status}: no poll");
    }
    let long = format!(r#"{{"ok":false,"error":"{}"}}"#, "x".repeat(300));
    let rig = Rig::new();
    rig.hub
        .set_override(Some(Box::new(move |p| (p == LINK).then(|| (400, long.clone())))));
    assert_eq!(rig.redeem().expect_err("fails"), Failure::Final("x".repeat(200)));
}

struct LoseFirstAnswer(Arc<FakeHub>, AtomicBool);

impl Transport for LoseFirstAnswer {
    fn post(&self, req: &Request<'_>) -> Result<Response, TransportError> {
        let answer = self.0.post(req);
        if req.path() == LINK && !self.1.swap(true, Ordering::SeqCst) {
            return Err(TransportError::Failed("connection reset".into()));
        }
        answer
    }
}

#[test]
fn a_lost_answer_and_the_same_attempt_again_make_one_device() {
    let rig = Rig::new();
    let lossy = LoseFirstAnswer(rig.hub.clone(), AtomicBool::new(false));
    let at = rig.attempt();
    let first = redeem(&rig.env_with(&lossy), &rig.dir, &at, "PC");
    assert_eq!(
        first.expect_err("lost"),
        Failure::Retry(format!("Could not reach {HUB}."))
    );
    let device = rig.hub.first_device().expect("the hub made it").id;
    assert_eq!(
        redeem(&rig.env_with(&lossy), &rig.dir, &at, "PC"),
        Ok("Anna".to_owned())
    );
    assert_eq!(rig.hub.first_device().expect("device").id, device);
    assert_eq!(rig.dir.load().expect("config").device, device);
    assert_eq!(rig.hub.count(LINK), 2);
    // a used code with another key is gone
    let other = Rig::new();
    assert_eq!(other.redeem(), Ok("Anna".to_owned()));
    let at2 = Attempt::new(
        &FixedKeys([9; 32]),
        Link {
            origin: HUB.into(),
            code: Code(CODE.into()),
        },
        0,
    )
    .expect("at");
    let dir2 = ConfigDir::new(other.tmp.path().join("cfg2"));
    assert_eq!(
        redeem(&other.env(), &dir2, &at2, "PC"),
        Err(Failure::Final(EXPIRED.into()))
    );
}

#[test]
fn nothing_happens_before_that_is_me() {
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    let cfg = rig.dir.load().expect("config");
    assert!(cfg.member.is_empty() && unfinished(&cfg) && !cfg.device.is_empty());
    let mut names = rig.files();
    names.sort();
    assert_eq!(names, ["config.json", "device.key", "state.json"]);
    for n in &names {
        let text = std::fs::read_to_string(rig.dir.path(n)).expect("file");
        assert!(!text.contains(CODE), "the code is in {n}");
    }
    let run = || {
        let clock = rig.clock.clone();
        let env = service::Env {
            dir: &rig.dir,
            transport: &*rig.hub,
            clock,
            sleeper: &*rig.sleeper,
            procs: &NoProcs,
        };
        service::run(&env, &mut |_| {})
    };
    assert_eq!(run(), service::Stopped::NotLinked);
    assert_eq!(rig.hub.count("/api/companion/sync"), 0);
    assert!(!Path::new("Interface/AddOns").exists());
    // That's me with no folder asks for one, and the run still waits for it
    assert_eq!(confirm(&rig.dir, "Anna", ""), Ok(false));
    assert_eq!(run(), service::Stopped::NotLinked);
    assert!(!Path::new("Interface/AddOns").exists());
    // with a folder it installs, and now the same run syncs
    rig.sleeper.cancel_at(rig.sleeper.count() + 3);
    assert_eq!(confirm(&rig.dir, "Anna", &rig.game()), Ok(true));
    assert!(rig.dir.load().expect("config").pending.is_none());
    assert_eq!(run(), service::Stopped::Cancelled);
    assert!(rig.hub.count("/api/companion/sync") >= 1);
}

struct NoProcs;

impl ProcessSource for NoProcs {
    fn processes(&self) -> Vec<ProcessFacts> {
        Vec::new()
    }
}

#[test]
fn cancelled_before_anything_sends_and_writes_nothing() {
    let rig = Rig::new();
    rig.sleeper.cancel_at(1);
    assert_eq!(rig.redeem(), Err(Failure::Cancelled));
    assert_eq!(rig.hub.count(LINK), 0);
    assert!(rig.hub.first_device().is_none() && rig.files().is_empty());
}

#[test]
fn cancelled_while_polling_leaves_nothing_on_the_hub_or_the_pc() {
    let rig = Rig::new();
    answer_with(&rig, STATUS, 200, r#"{"ok":true,"linked":false}"#);
    rig.sleeper.cancel_at(3);
    assert_eq!(rig.redeem(), Err(Failure::Cancelled));
    assert_eq!(rig.hub.count(UNLINK), 1);
    assert!(rig.hub.first_device().is_none() && rig.files().is_empty());
}

#[test]
fn a_hub_that_cannot_be_asked_to_forget_is_named() {
    let rig = Rig::new();
    rig.hub.set_override(Some(Box::new(|p| {
        (p == STATUS || p == UNLINK).then(|| (503, "{}".to_owned()))
    })));
    rig.sleeper.cancel_at(3);
    assert_eq!(rig.redeem(), Err(Failure::Final(NOT_FORGOTTEN.into())));
    assert!(rig.files().is_empty());
    let rig = Rig::new();
    rig.hub.set_override(Some(Box::new(|p| {
        (p == STATUS || p == UNLINK).then(|| (503, "{}".to_owned()))
    })));
    let want = format!("Could not reach {HUB}. {NOT_FORGOTTEN}");
    assert_eq!(rig.redeem(), Err(Failure::Final(want)));
}

#[test]
fn the_status_branches_after_the_200() {
    for (status, body, want) in [
        (
            401,
            "{}",
            "The site did not accept this PC; press Connect this PC again.",
        ),
        (400, r#"{"ok":false,"error":"nope"}"#, "nope"),
        (413, "{}", &format!("Could not reach {HUB}.")),
        (200, r#"{"ok":true,"linked":false}"#, &format!("Could not reach {HUB}.")),
    ] {
        let rig = Rig::new();
        answer_with(&rig, STATUS, status, body);
        assert_eq!(rig.redeem(), Err(Failure::Final(want.to_owned())), "{status}");
        assert!(
            rig.hub.first_device().is_none() && rig.files().is_empty(),
            "{status}: undone"
        );
        // 413 and the unlinked 200 are asked again until the ten minutes are over, 400 and 401 are not
        let polls = rig.hub.count(STATUS);
        assert_eq!(polls > 1, matches!(status, 413 | 200), "{status}: {polls} polls");
        assert!(polls <= 121);
    }
}

#[test]
fn a_config_folder_that_cannot_be_written_leaves_no_device_on_the_hub() {
    let rig = Rig::new();
    // a folder where the key file goes: the 200 comes, the key cannot be stored
    std::fs::create_dir_all(rig.dir.path("device.key")).expect("blocker");
    let Err(Failure::Final(text)) = rig.redeem() else {
        panic!("final");
    };
    assert!(text.starts_with("The settings could not be saved"), "{text}");
    assert!(rig.hub.first_device().is_none());
    assert_eq!(rig.hub.count(UNLINK), 1);
    assert!(!rig.dir.path("config.json").exists());
}

#[test]
fn forget_asks_the_hub_and_deletes_the_files() {
    let rig = Rig::new();
    assert!(forget(&rig.env(), &rig.dir), "nothing to forget is done");
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    assert!(forget(&rig.env(), &rig.dir));
    assert_eq!(rig.hub.count(UNLINK), 1, "a number the hub has not seen, so no 409");
    assert!(rig.hub.first_device().is_none() && rig.files().is_empty());
    // the hub already lost it: 401 counts as done
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    let id = rig.hub.first_device().expect("device").id;
    rig.hub.remove(&id);
    assert!(forget(&rig.env(), &rig.dir));
    // the hub away: false, and the files go all the same
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    answer_with(&rig, UNLINK, 502, "{}");
    assert!(!forget(&rig.env(), &rig.dir));
    assert!(rig.files().is_empty());
}

#[test]
fn an_unfinished_link_is_forgotten_when_connect_is_pressed_again() {
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    let old = rig.hub.first_device().expect("device").id;
    rig.hub.mint_code(CODE, "Anna");
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    assert!(rig.hub.count(UNLINK) >= 1, "the old device was asked about");
    assert_ne!(rig.hub.first_device().expect("device").id, old);
}

#[test]
fn a_linked_pc_asks_nothing_and_a_removed_one_takes_the_link() {
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    assert_eq!(confirm(&rig.dir, "Anna", ""), Ok(false));
    let sent = rig.hub.count(LINK);
    let same = "This PC is already connected to https://friends.example.org as Anna.";
    assert_eq!(rig.redeem(), Err(Failure::Final(same.into())));
    let other = Attempt::new(
        &rig.keys,
        Link {
            origin: "https://other.example".into(),
            code: Code(CODE.into()),
        },
        0,
    )
    .expect("attempt");
    let want = "This PC is connected to https://friends.example.org. The link was for https://other.example. \
                To connect it to another site, remove this PC on your profile on https://friends.example.org first.";
    assert_eq!(
        redeem(&rig.env(), &rig.dir, &other, "PC"),
        Err(Failure::Final(want.into()))
    );
    assert_eq!(rig.hub.count(LINK), sent, "nothing was sent");
    let store = rig.dir.open_store().expect("store");
    store.update(|s| s.revoked = true).expect("revoke");
    let id = rig.hub.first_device().expect("device").id;
    rig.hub.remove(&id);
    rig.hub.mint_code(CODE, "Ben");
    assert_eq!(rig.redeem(), Ok("Ben".to_owned()));
}

#[test]
fn a_link_by_hand_in_progress_is_forgotten_at_connect() {
    let rig = Rig::new();
    let store = rig.dir.open_store().expect("store");
    let keys = FixedKeys([5; 32]);
    let env = link::Env {
        keys: &keys,
        ..rig.env()
    };
    let p = link::start(&env, &rig.dir, &store, HUB, "PC").expect("by hand");
    assert!(!p.code.is_empty());
    let by_hand = rig.hub.first_device().expect("device").id;
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    assert_eq!(rig.hub.count(UNLINK), 0, "it expires on the hub, it is not unlinked");
    assert_ne!(rig.dir.load().expect("config").device, by_hand);
    assert!(unfinished(&rig.dir.load().expect("config")));
}

#[test]
fn confirm_keeps_only_a_game_folder() {
    let rig = Rig::new();
    assert_eq!(
        confirm(&rig.dir, "Anna", ""),
        Err("This PC is no longer connected. Press Connect this PC on the site again.".into())
    );
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    assert_eq!(confirm(&rig.dir, "Anna", "/no/such/folder"), Ok(false));
    assert!(rig.dir.load().expect("config").game.is_empty());
}

#[test]
fn a_failed_install_leaves_the_link_unfinished_and_undo_undoes_it() {
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    let game = rig.game();
    std::fs::write(Path::new(&game).join("Interface/AddOns"), "a file, not a folder").expect("blocker");
    let text = confirm(&rig.dir, "Anna", &game).expect_err("blocked");
    assert!(text.starts_with("Cannot create the AddOns folder"), "{text}");
    let cfg = rig.dir.load().expect("config");
    assert!(unfinished(&cfg) && cfg.member.is_empty(), "still unfinished");
    assert!(forget(&rig.env(), &rig.dir));
    assert!(rig.hub.first_device().is_none() && rig.files().is_empty());
}
