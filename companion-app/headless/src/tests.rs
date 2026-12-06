//! The commands against the in-process hub, in a temporary home: no network, no sleeping, no
//! process started (`systemctl` is a recorder).
use super::*;
use forever_friends_core::fake_hub::{FakeClock, FakeHub, FakeSleeper, FixedKeys};
use forever_friends_core::gamefind::ProcessFacts;
use std::sync::Mutex;

const HUB: &str = "https://hub.test";

struct Procs(Vec<ProcessFacts>);

impl ProcessSource for Procs {
    fn processes(&self) -> Vec<ProcessFacts> {
        self.0.clone()
    }
}

struct T {
    tmp: tempfile::TempDir,
    hub: Arc<FakeHub>,
    clock: Arc<FakeClock>,
    sleeper: FakeSleeper,
    procs: Procs,
    calls: Mutex<Vec<String>>,
}

impl T {
    fn new() -> Self {
        let tmp = tempfile::tempdir().expect("temp");
        for d in ["Interface", "WTF/Account/ACC/SavedVariables"] {
            std::fs::create_dir_all(tmp.path().join("World of Warcraft/_forever_").join(d)).expect("mkdir");
        }
        let clock = Arc::new(FakeClock::new(1_800_000_000));
        Self {
            sleeper: FakeSleeper::new(clock.clone()),
            tmp,
            hub: Arc::new(FakeHub::new()),
            clock,
            procs: Procs(Vec::new()),
            calls: Mutex::new(Vec::new()),
        }
    }

    fn game(&self) -> PathBuf {
        self.tmp.path().join("World of Warcraft/_forever_")
    }

    fn cfg(&self) -> ConfigDir {
        ConfigDir::new(self.tmp.path().join("cfg"))
    }

    /// Run one command with `input` as what is typed; its exit code and output.
    fn cmd(&self, cmd: &str, o: &Opts, input: &str) -> (u8, String) {
        let systemctl = |a: &[&str]| {
            self.calls.lock().expect("lock").push(a.join(" "));
            Ok("inactive".to_owned())
        };
        let mut input = input.as_bytes();
        let mut out = Vec::new();
        let mut c = Ctx {
            dir_path: self.tmp.path().join("cfg"),
            dir: self.cfg(),
            unit_dir: self.tmp.path().join("units"),
            exe: PathBuf::from("/home/deck/bin/forever-friends-headless"),
            hostname: "steamdeck".into(),
            transport: &*self.hub,
            clock: self.clock.clone(),
            sleeper: &self.sleeper,
            keys: &FixedKeys([7; 32]),
            procs: &self.procs,
            systemctl: &systemctl,
            input: &mut input,
            out: &mut out,
        };
        let code = dispatch(&mut c, cmd, o);
        (code, String::from_utf8(out).expect("utf-8"))
    }

    fn opts(&self) -> Opts {
        Opts {
            hub: Some(HUB.into()),
            game: Some(self.game().display().to_string()),
            ..Opts::default()
        }
    }

    /// `setup` with the member pressing Link at the first poll.
    fn setup(&self) -> (u8, String) {
        let hub = self.hub.clone();
        self.sleeper.on_poll(move |_| {
            let code = hub.first_device().expect("device").code;
            hub.approve(&code, "Anna");
        });
        self.cmd("setup", &self.opts(), "")
    }
}

#[test]
fn parse_takes_flags_then_environment() {
    let args: Vec<String> = ["setup", "--hub", "https://a", "--yes"].map(String::from).to_vec();
    let env = |k: &str| (k == "FF_HUB" || k == "FF_GAME").then(|| format!("env-{k}"));
    let (cmd, o) = parse(&args, env).expect("parses");
    assert_eq!(cmd, "setup");
    assert_eq!(o.hub.as_deref(), Some("https://a"));
    assert_eq!(o.game.as_deref(), Some("env-FF_GAME"));
    assert!(o.yes && o.name.is_none());
    let args: Vec<String> = ["service", "install"].map(String::from).to_vec();
    assert_eq!(parse(&args, |_| None).expect("parses").0, "service install");
    assert!(parse(&["run".into(), "--hub".into()], |_| None).is_err());
}

#[test]
fn setup_without_a_dialogue_links_and_installs_then_a_second_run_does_not_link_again() {
    let t = T::new();
    let (code, out) = t.setup();
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("Your code: ") && out.contains("Linked as Anna."), "{out}");
    assert!(out.contains(&format!("{HUB}/companion/link?code=")), "{out}");
    let cfg = t.cfg().load().expect("config");
    assert_eq!((cfg.member.as_str(), cfg.device_name.as_str()), ("Anna", "steamdeck"));
    assert!(
        t.game()
            .join("Interface/AddOns/ForeverFriends/ForeverFriends.toc")
            .is_file()
    );
    assert!(t.game().join("Interface/AddOns/ForeverFriendsData").is_dir());

    let (code, out) = t.cmd("setup", &Opts::default(), "\n\n");
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("This PC is linked to https://hub.test as Anna."), "{out}");
    assert_eq!(t.hub.count("/api/companion/link"), 1);
}

#[test]
fn setup_asks_and_says_which_flag_is_missing() {
    let t = T::new();
    let (code, out) = t.cmd("setup", &Opts::default(), "");
    assert_eq!(code, 1);
    assert!(out.contains("--hub or FF_HUB"), "{out}");
    let typed = format!("{HUB}\n{}\n", t.tmp.path().join("nowhere").display());
    let (code, out) = t.cmd("setup", &Opts::default(), &typed);
    assert_eq!(code, 1);
    assert!(out.contains("--game or FF_GAME"), "{out}");
}

#[test]
fn an_expired_code_exits_2() {
    let t = T::new();
    let (code, out) = t.cmd("setup", &t.opts(), "");
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("The code expired or was declined. Run setup again for a new one.\n"),
        "{out}"
    );
}

#[test]
fn run_syncs_and_writes_the_member_list_until_cancelled() {
    let t = T::new();
    let (code, out) = t.cmd("run", &Opts::default(), "");
    let want = format!(
        "This PC is not linked (settings folder: {}). Run setup first.\n",
        t.tmp.path().join("cfg").display()
    );
    assert_eq!((code, out), (1, want));
    t.setup();
    t.hub.set_roster(r#"{"members":[{"name":"Anna","characters":[]}]}"#);
    t.sleeper.on_poll(|_| {});
    t.sleeper.cancel_at(t.sleeper.count() + 7);
    let (code, out) = t.cmd("run", &Opts::default(), "");
    assert_eq!(code, 0, "{out}");
    assert_eq!(t.hub.sync_bodies().len(), 1); // 60 seconds, idle: one sync
    let data = std::fs::read_to_string(t.game().join("Interface/AddOns/ForeverFriendsData/Data.lua")).expect("data");
    assert!(data.contains("Anna"), "{data}");
    let log = std::fs::read_to_string(t.cfg().path(LOG_FILE)).expect("log");
    assert!(log.contains("started") && log.contains("stopped"), "{log}");
}

#[test]
fn status_explains_what_it_sees() {
    let t = T::new();
    let (_, out) = t.cmd("status", &Opts::default(), "");
    assert!(
        out.contains("Link: not linked") && out.contains("Game folder: not set"),
        "{out}"
    );
    t.setup();
    let (code, out) = t.cmd("status", &Opts::default(), "");
    assert_eq!(code, 0);
    let spelled = format!(
        "spelled on disk: {}, {}",
        Path::new("Interface").join("AddOns").display(),
        Path::new("WTF").join("Account").display()
    );
    for want in [
        spelled.as_str(),
        "linked to https://hub.test as Anna",
        "Last answer from the site: never",
        "Addon ForeverFriends: installed, version",
        "SavedVariables: 0 file(s)",
        "Game running: no (0 processes seen)",
        "Service forever-friends.service: inactive, inactive (unit file: not installed)",
    ] {
        assert!(out.contains(want), "{want:?} not in\n{out}");
    }
    let mut t = t;
    t.procs = Procs(vec![ProcessFacts {
        exe: t.game().join("Wow").display().to_string(),
        ..ProcessFacts::default()
    }]);
    let (_, out) = t.cmd("status", &Opts::default(), "");
    assert!(out.contains("Game running: yes (rule: native)"), "{out}");
}

#[test]
fn service_install_waits_for_the_link_then_writes_and_starts_the_unit() {
    let t = T::new();
    assert_eq!(t.cmd("service install", &Opts::default(), "").0, 1);
    t.setup();
    let (code, out) = t.cmd("service install", &Opts::default(), "");
    assert_eq!(code, 0, "{out}");
    let unit = std::fs::read_to_string(t.tmp.path().join("units").join(UNIT)).expect("unit");
    let exe = quote(Path::new("/home/deck/bin/forever-friends-headless"));
    let want = format!(
        "ExecStart={exe} run --config-dir {}\n",
        quote(&t.tmp.path().join("cfg"))
    );
    assert!(
        unit.contains(&want) && unit.contains("WantedBy=default.target"),
        "{unit}"
    );
    let calls = t.calls.lock().expect("lock").clone();
    assert_eq!(
        calls,
        [
            "--user daemon-reload",
            "--user enable forever-friends.service",
            "--user restart forever-friends.service"
        ]
    );
    t.cmd("service remove", &Opts::default(), "");
    assert!(!t.tmp.path().join("units").join(UNIT).exists());
}

#[test]
fn remove_unlinks_and_takes_away_what_it_put_there() {
    let t = T::new();
    t.setup();
    t.cmd("service install", &Opts::default(), "");
    assert_eq!(t.cmd("remove", &Opts::default(), "no\n").0, 0);
    assert!(t.cfg().path(CONFIG_FILE).exists());
    let (code, out) = t.cmd(
        "remove",
        &Opts {
            yes: true,
            ..Opts::default()
        },
        "",
    );
    assert_eq!(code, 0, "{out}");
    assert_eq!(t.hub.count("/api/companion/unlink"), 1);
    assert!(!t.game().join("Interface/AddOns/ForeverFriends").exists());
    assert!(!t.game().join("Interface/AddOns/ForeverFriendsData").exists());
    assert!(!t.tmp.path().join("cfg").exists() && !t.tmp.path().join("units").join(UNIT).exists());
}
