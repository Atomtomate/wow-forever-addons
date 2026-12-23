//! Against the fake hub; nothing sleeps.
use super::*;
use crate::config::ConfigDir;
use crate::fake_hub::{FakeClock, FakeHub, FakeSleeper, FixedKeys};
use crate::platform::NoProcesses;
use crate::transport::{Request, Response, Transport, TransportError};
use std::sync::Arc;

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
    fn redeem(&self) -> Result<String, Failure> {
        redeem(&self.env(), &self.dir, &attempt(HUB, 3), "PC")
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

/// An attempt at `origin` whose key is made from `seed`; the rig's own keys are `[3; 32]`.
fn attempt(origin: &str, seed: u8) -> Attempt {
    let link = Link {
        origin: origin.to_owned(),
        code: CODE.to_owned(),
    };
    Attempt::new(&FixedKeys([seed; 32]), link).expect("attempt")
}

/// The hub answers `status` with `body` to these paths and behaves as usual to the others.
fn answer_with(rig: &Rig, paths: &[&str], status: u16, body: &str) {
    let paths: Vec<String> = paths.iter().map(|p| (*p).to_owned()).collect();
    let body = body.to_owned();
    rig.hub.set_override(Some(Box::new(move |p| {
        paths.iter().any(|q| q == p).then(|| (status, body.clone()))
    })));
}

const LINK: &str = "/api/companion/link";
const STATUS: &str = "/api/companion/link/status";
const UNLINK: &str = "/api/companion/unlink";

#[test]
fn every_row_of_the_answers_table() {
    let gone = format!("Could not reach {HUB}. On the site, press Connect this PC again.");
    let long = format!(r#"{{"ok":false,"error":"{}"}}"#, "x".repeat(300));
    let cut = "x".repeat(200);
    let rows = [
        (400, r#"{"ok":false,"error":"bad\u0007 key"}"#, "bad key"),
        (400, r#"{"ok":false}"#, "The site refused this PC."),
        (400, long.as_str(), cut.as_str()),
        (410, r#"{"ok":false,"error":"gone"}"#, EXPIRED),
        (
            429,
            "{}",
            "Too many tries from this network; try again in a few minutes.",
        ),
        (401, "{}", gone.as_str()),
        (413, "{}", gone.as_str()),
        (500, "{}", gone.as_str()),
        (200, r#"{"ok":true,"device":"0123456789abcdef"}"#, gone.as_str()),
        (200, "<html>", gone.as_str()),
    ];
    for (status, body, want) in rows {
        let rig = Rig::new();
        answer_with(&rig, &[LINK], status, body);
        assert_eq!(rig.redeem(), Err(Failure::Final(want.to_owned())), "{status} {body}");
        assert!(rig.files().is_empty(), "{status}: nothing stored");
        assert_eq!(rig.hub.count(STATUS), 0, "{status}: no poll");
    }
}

struct Down;

impl Transport for Down {
    fn post(&self, _: &Request<'_>) -> Result<Response, TransportError> {
        Err(TransportError::Failed("connection reset".into()))
    }
}

#[test]
fn no_answer_at_all_ends_the_attempt_and_stores_nothing() {
    let rig = Rig::new();
    let result = redeem(&rig.env_with(&Down), &rig.dir, &attempt(HUB, 3), "PC");
    let want = format!("Could not reach {HUB}. On the site, press Connect this PC again.");
    assert_eq!(result, Err(Failure::Final(want)));
    assert!(rig.files().is_empty() && rig.hub.first_device().is_none());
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
        // a run that syncs would never end on this clock
        rig.sleeper.cancel_at(rig.sleeper.count() + 3);
        let clock = rig.clock.clone();
        let env = service::Env {
            dir: &rig.dir,
            transport: &*rig.hub,
            clock,
            sleeper: &*rig.sleeper,
            procs: &NoProcesses,
        };
        service::run(&env, &mut |_| {})
    };
    let addons = Path::new(&rig.game()).join("Interface/AddOns");
    assert_eq!(run(), service::Stopped::NotLinked);
    assert_eq!(rig.hub.count("/api/companion/sync"), 0);
    assert!(!addons.exists());
    // That's me with no folder asks for one, and the run still waits for it
    assert_eq!(confirm(&rig.dir, "Anna", ""), Ok(false));
    assert_eq!(run(), service::Stopped::NotLinked);
    assert!(!addons.exists());
    // with a folder it installs, and now the same run syncs
    assert_eq!(confirm(&rig.dir, "Anna", &rig.game()), Ok(true));
    assert!(addons.exists() && rig.dir.load().expect("config").pending.is_none());
    assert_eq!(run(), service::Stopped::Cancelled);
    assert!(rig.hub.count("/api/companion/sync") >= 1);
}

#[test]
fn cancelled_leaves_nothing_on_the_hub_or_the_pc() {
    // the sleeper's call that is cancelled, and what had reached the hub by then: the call that
    // opens `redeem`, and the first wait between two status checks
    for (cancel_at, sent) in [(1, 0), (3, 1)] {
        let rig = Rig::new();
        answer_with(&rig, &[STATUS], 200, r#"{"ok":true,"linked":false}"#);
        rig.sleeper.cancel_at(cancel_at);
        assert_eq!(rig.redeem(), Err(Failure::Cancelled), "cancelled at {cancel_at}");
        assert_eq!(
            (rig.hub.count(LINK), rig.hub.count(UNLINK)),
            (sent, sent),
            "at {cancel_at}"
        );
        assert!(
            rig.hub.first_device().is_none() && rig.files().is_empty(),
            "at {cancel_at}"
        );
    }
}

#[test]
fn a_hub_that_cannot_be_asked_to_forget_is_named() {
    let late = format!("Could not reach {HUB}. {NOT_FORGOTTEN}");
    // cancelled while polling, and the ten minutes over (0: never cancelled)
    for (cancel_at, want) in [(3, NOT_FORGOTTEN), (0, late.as_str())] {
        let rig = Rig::new();
        answer_with(&rig, &[STATUS, UNLINK], 503, "{}");
        rig.sleeper.cancel_at(cancel_at);
        assert_eq!(
            rig.redeem(),
            Err(Failure::Final(want.to_owned())),
            "cancel at {cancel_at}"
        );
        assert!(rig.files().is_empty());
    }
}

#[test]
fn the_status_branches_after_the_200() {
    let gone = format!("Could not reach {HUB}.");
    let rows = [
        (
            401,
            "{}",
            "The site did not accept this PC; press Connect this PC again.",
        ),
        (400, r#"{"ok":false,"error":"nope"}"#, "nope"),
        (413, "{}", gone.as_str()),
        (200, r#"{"ok":true,"linked":false}"#, gone.as_str()),
    ];
    for (status, body, want) in rows {
        let rig = Rig::new();
        answer_with(&rig, &[STATUS], status, body);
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
    // what happens to the hub before Undo, and whether it then confirms: nothing; it already lost
    // the device (401 counts as done); it is away
    type Before = fn(&Rig);
    let cases: [(Before, bool); 3] = [
        (|_| {}, true),
        (|r| r.hub.remove(&r.hub.first_device().expect("device").id), true),
        (|r| answer_with(r, &[UNLINK], 502, "{}"), false),
    ];
    for (before, confirmed) in cases {
        let rig = Rig::new();
        assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
        before(&rig);
        assert_eq!(forget(&rig.env(), &rig.dir), confirmed);
        assert_eq!(rig.hub.count(UNLINK), 1, "a number the hub has not seen, so no 409");
        assert_eq!(
            rig.hub.first_device().is_none(),
            confirmed,
            "the hub holds it unless it confirmed"
        );
        assert!(rig.files().is_empty());
    }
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
    // one the hub cannot be asked to forget ends the attempt before a code is sent
    let sent = rig.hub.count(LINK);
    answer_with(&rig, &[UNLINK], 503, "{}");
    assert_eq!(rig.redeem(), Err(Failure::Final(NOT_FORGOTTEN.into())));
    assert_eq!(rig.hub.count(LINK), sent);
}

#[test]
fn a_linked_pc_asks_nothing_and_a_removed_one_takes_the_link() {
    let rig = Rig::new();
    assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
    assert_eq!(confirm(&rig.dir, "Anna", ""), Ok(false));
    let sent = rig.hub.count(LINK);
    let same = "This PC is already connected to https://friends.example.org as Anna. \
                To connect it to another account, remove this PC on Anna's profile first.";
    assert_eq!(rig.redeem(), Err(Failure::Final(same.into())));
    let other = attempt("https://other.example", 3);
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
    assert_eq!(confirm(&rig.dir, "Ben", ""), Ok(false));
    let store = rig.dir.open_store().expect("store");
    assert!(
        service::is_linked(&rig.dir.load().expect("config"), &store),
        "it syncs again"
    );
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
    // also when the site then refuses the code
    let rig = Rig::new();
    link::start(&rig.env(), &rig.dir, &rig.dir.open_store().expect("store"), HUB, "PC").expect("by hand");
    answer_with(&rig, &[LINK], 410, "{}");
    assert_eq!(rig.redeem(), Err(Failure::Final(EXPIRED.into())));
    assert!(rig.dir.load().expect("config").pending.is_none());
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
fn a_failed_install_names_the_folder_and_leaves_the_link_unfinished_for_undo() {
    // a file where the folder for the addons goes, and where the addon's own goes
    for blocked in ["Interface/AddOns", "Interface/AddOns/ForeverFriends"] {
        let rig = Rig::new();
        assert_eq!(rig.redeem(), Ok("Anna".to_owned()));
        let game = rig.game();
        let file = Path::new(&game).join(blocked);
        std::fs::create_dir_all(file.parent().expect("parent")).expect("folder");
        std::fs::write(file, "a file, not a folder").expect("blocker");
        let text = confirm(&rig.dir, "Anna", &game).expect_err("blocked");
        assert!(text.contains("_forever_") && text.contains("AddOns: "), "{text}");
        let cfg = rig.dir.load().expect("config");
        assert!(unfinished(&cfg) && cfg.member.is_empty(), "still unfinished");
        assert!(forget(&rig.env(), &rig.dir));
        assert!(rig.hub.first_device().is_none() && rig.files().is_empty());
    }
}
