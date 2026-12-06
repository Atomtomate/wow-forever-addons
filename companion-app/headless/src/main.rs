//! The Forever Friends companion without a window, for the Steam Deck (D10): `setup`, `run`,
//! `status`, `remove` and `service install|remove` for a `systemctl --user` unit. The port of
//! the Go program's commands (`companion/internal/app`) onto `forever-friends-core`.

use forever_friends_core::app_log::{self, Logger};
use forever_friends_core::clock::{CancelFlag, Clock, Sleeper, SystemClock, SystemSleeper, format_utc};
use forever_friends_core::config::{
    CONFIG_FILE, Config, ConfigDir, KEY_FILE, LOCK_FILE, LOG_FILE, STATE_FILE, STOP_FILE, Store,
};
use forever_friends_core::gamefind::{self, ProcessSource};
use forever_friends_core::hub::{Answer, Client, Outcome, parse_origin};
use forever_friends_core::install::{self, embedded::Embedded};
use forever_friends_core::instance::{self, LockError};
use forever_friends_core::key::{KeySource, OsKeys};
use forever_friends_core::link::{self, LinkError};
use forever_friends_core::pathx::{self, Style};
use forever_friends_core::savedvars::{self, Snapshot};
use forever_friends_core::syncer::{Syncer, World};
use forever_friends_core::transport::Transport;
use forever_friends_core::transport::ureq::UreqTransport;
use forever_friends_core::wire::{Roster, SyncRequest, SyncResponse};
use forever_friends_core::{atomic_file, dataaddon, platform};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::sync::Arc;
use std::time::{Duration, UNIX_EPOCH};

const UNIT: &str = "forever-friends.service";
const LOG_MAX: u64 = 256 << 10;
const USAGE: &str = "Usage: forever-friends-headless <command> [options]
  setup             link this PC to the site and install the addon
                    --hub URL (FF_HUB), --game DIR (FF_GAME), --name NAME (FF_NAME)
  run               the background loop (what the service runs)
  status            what the program sees
  service install   write, enable and start the systemctl --user unit
  service remove    stop, disable and delete it
  remove [--yes]    unlink this PC and remove what the companion put on it
Every command takes --config-dir DIR (FF_CONFIG_DIR).";

/// Everything a command takes from outside; tests pass fakes.
struct Ctx<'a> {
    dir_path: PathBuf,
    dir: ConfigDir,
    unit_dir: PathBuf,
    exe: PathBuf,
    hostname: String,
    transport: &'a dyn Transport,
    clock: Arc<dyn Clock>,
    sleeper: &'a dyn Sleeper,
    keys: &'a dyn KeySource,
    procs: &'a dyn ProcessSource,
    /// Runs `systemctl` with these arguments: its output, or why it failed.
    systemctl: &'a dyn Fn(&[&str]) -> Result<String, String>,
    input: &'a mut dyn BufRead,
    out: &'a mut dyn Write,
}

#[derive(Debug, Default, PartialEq)]
struct Opts {
    hub: Option<String>,
    game: Option<String>,
    name: Option<String>,
    config_dir: Option<String>,
    yes: bool,
}

macro_rules! say {
    ($c:expr, $($a:tt)*) => {{
        let _ = writeln!($c.out, $($a)*);
    }};
}

fn parse(args: &[String], env: impl Fn(&str) -> Option<String>) -> Result<(String, Opts), String> {
    let mut it = args.iter();
    let mut cmd = it.next().ok_or("no command")?.clone();
    if cmd == "service" {
        cmd = format!("service {}", it.next().map_or("", String::as_str));
    }
    let mut o = Opts::default();
    while let Some(a) = it.next() {
        let slot = match a.as_str() {
            "--yes" => {
                o.yes = true;
                continue;
            }
            "--hub" => &mut o.hub,
            "--game" => &mut o.game,
            "--name" => &mut o.name,
            "--config-dir" => &mut o.config_dir,
            _ => return Err(format!("unknown option {a}")),
        };
        *slot = Some(it.next().ok_or(format!("{a} needs a value"))?.clone());
    }
    for (slot, var) in [
        (&mut o.hub, "FF_HUB"),
        (&mut o.game, "FF_GAME"),
        (&mut o.name, "FF_NAME"),
        (&mut o.config_dir, "FF_CONFIG_DIR"),
    ] {
        if slot.is_none() {
            *slot = env(var).filter(|v| !v.is_empty());
        }
    }
    Ok((cmd, o))
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let env = |k: &str| std::env::var(k).ok();
    let (cmd, opts) = match parse(&args, env) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}\n{USAGE}");
            return ExitCode::FAILURE;
        }
    };
    let base = env("XDG_CONFIG_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env("HOME").unwrap_or_default()).join(".config"));
    let dir_path = opts
        .config_dir
        .clone()
        .map_or_else(|| base.join("forever-friends"), PathBuf::from);
    let transport = UreqTransport::new(Duration::from_secs(20));
    let procs = platform::host_process_source();
    let sleeper = SystemSleeper::new(CancelFlag::new());
    let systemctl = |a: &[&str]| match Command::new("systemctl").args(a).output() {
        Ok(o) if o.status.success() => Ok(String::from_utf8_lossy(&o.stdout).trim().to_owned()),
        Ok(o) => Err(format!(
            "{}{}",
            String::from_utf8_lossy(&o.stdout).trim(),
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        Err(e) => Err(e.to_string()),
    };
    let mut input = io::stdin().lock();
    let mut out = io::stdout().lock();
    let mut c = Ctx {
        dir: ConfigDir::new(&dir_path),
        dir_path,
        unit_dir: base.join("systemd").join("user"),
        exe: std::env::current_exe().unwrap_or_default(),
        hostname: std::fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|h| h.trim().to_owned())
            .unwrap_or_default(),
        transport: &transport,
        clock: Arc::new(SystemClock),
        sleeper: &sleeper,
        keys: &OsKeys,
        procs: &*procs,
        systemctl: &systemctl,
        input: &mut input,
        out: &mut out,
    };
    ExitCode::from(dispatch(&mut c, &cmd, &opts))
}

fn dispatch(c: &mut Ctx<'_>, cmd: &str, o: &Opts) -> u8 {
    match cmd {
        "setup" => setup(c, o),
        "run" => run(c),
        "status" => status(c),
        "remove" => remove(c, o),
        "service install" => service_install(c),
        "service remove" => {
            service_remove(c);
            0
        }
        _ => {
            say!(c, "{USAGE}");
            1
        }
    }
}

fn user_agent() -> String {
    format!("ForeverFriendsCompanion/{}", forever_friends_core::version())
}

fn carried() -> install::Toc {
    install::read_toc(&Embedded).unwrap_or_default()
}

fn is_linked(cfg: &Config, store: &Store) -> bool {
    !cfg.device.is_empty() && !cfg.member.is_empty() && cfg.pending.is_none() && !store.snapshot().revoked
}

/// One line read from the input, or `default` on an empty line or at the end; `None` when both
/// are empty.
fn ask(c: &mut Ctx<'_>, prompt: &str, default: &str) -> Option<String> {
    if default.is_empty() {
        let _ = write!(c.out, "{prompt}: ");
    } else {
        let _ = write!(c.out, "{prompt} [{default}]: ");
    }
    let _ = c.out.flush();
    let mut line = String::new();
    let _ = c.input.read_line(&mut line);
    let line = line.trim();
    let answer = if line.is_empty() { default } else { line };
    (!answer.is_empty()).then(|| answer.to_owned())
}

fn setup(c: &mut Ctx<'_>, o: &Opts) -> u8 {
    let (mut cfg, store) = match (c.dir.load(), c.dir.open_store()) {
        (Ok(cfg), Ok(store)) => (cfg, store),
        (Err(e), _) | (_, Err(e)) => {
            say!(c, "The saved settings in {} cannot be read: {e}", c.dir_path.display());
            return 1;
        }
    };
    let saved_hub = cfg.hub.clone();
    let hub = o
        .hub
        .clone()
        .or_else(|| ask(c, "Site address (shown on the site's /companion page)", &saved_hub));
    let hub = match hub.as_deref().map(parse_origin) {
        Some(Ok(h)) => h,
        Some(Err(e)) => {
            say!(c, "{e}");
            return 1;
        }
        None => {
            say!(c, "No site address: give it with --hub or FF_HUB.");
            return 1;
        }
    };
    let saved_game = cfg.game.clone();
    let game = o.game.clone().or_else(|| {
        ask(
            c,
            "Game folder (the _forever_ folder inside World of Warcraft)",
            &saved_game,
        )
    });
    let is_dir = |p: &str| pathx::is_dir_ci(Path::new(p));
    let Some(game) = game.and_then(|g| gamefind::normalize(Style::host(), &g, &is_dir)) else {
        say!(
            c,
            "That is not the game's _forever_ folder (it holds Interface and WTF). Give it with --game or FF_GAME."
        );
        return 1;
    };
    if is_linked(&cfg, &store) && cfg.hub == hub {
        say!(c, "This PC is linked to {hub} as {}.", cfg.member);
    } else {
        if let Err(code) = link_pc(c, &store, &cfg, &hub, o) {
            return code;
        }
        cfg = match c.dir.load() {
            Ok(cfg) => cfg,
            Err(e) => {
                say!(c, "The saved settings cannot be read: {e}");
                return 1;
            }
        };
    }
    cfg.game = game;
    let game = PathBuf::from(&cfg.game);
    if let Err(e) = c.dir.save(cfg) {
        say!(c, "Cannot save the settings: {e}");
        return 1;
    }
    match install_addons(&game) {
        Ok(line) => say!(c, "{line}"),
        Err(e) => {
            say!(c, "{e}");
            return 1;
        }
    }
    say!(
        c,
        "Set up. Start it in the background with: {} service install",
        c.exe.display()
    );
    0
}

/// `docs/CONTRACT.md` §3.1: resume or start a link, show the code, wait for the member.
fn link_pc(c: &mut Ctx<'_>, store: &Store, cfg: &Config, hub: &str, o: &Opts) -> Result<(), u8> {
    let ua = user_agent();
    let env = link::Env {
        transport: c.transport,
        user_agent: &ua,
        clock: &*c.clock,
        sleeper: c.sleeper,
        keys: c.keys,
    };
    let p = match link::resume(cfg, hub, c.clock.now_unix()) {
        Some(p) => p,
        None => {
            let name = o.name.as_deref().unwrap_or(&c.hostname);
            link::start(&env, &c.dir, store, hub, name).map_err(|e| {
                say!(c, "{e}");
                1
            })?
        }
    };
    let code: String = p
        .code
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric() || *ch == '-')
        .collect();
    say!(c, "Your code: {code}");
    say!(
        c,
        "Open {hub}/companion/link?code={code} where you are logged in to the site and press Link."
    );
    let minutes = (p.expires_unix - c.clock.now_unix()) / 60 + 1;
    say!(
        c,
        "Waiting up to {minutes} minutes (Ctrl+C stops; run setup again to go on with the same code)..."
    );
    let (cfg, key) = match (c.dir.load(), c.dir.load_key()) {
        (Ok(cfg), Ok(key)) => (cfg, key),
        (Err(e), _) | (_, Err(e)) => {
            say!(c, "{e}");
            return Err(1);
        }
    };
    let client = Client {
        origin: hub,
        device: &cfg.device,
        key: &key,
        seq: store,
        transport: c.transport,
        user_agent: &ua,
    };
    match link::wait(&env, &client, &c.dir, &p) {
        Ok(member) => {
            say!(c, "Linked as {member}.");
            Ok(())
        }
        Err(LinkError::Expired) => {
            say!(c, "The code expired or was declined. Run setup again for a new one.");
            Err(2)
        }
        Err(e) => {
            say!(c, "{e}");
            Err(1)
        }
    }
}

/// D7 job 1: put the carried addon and an empty member list in place, or update them.
fn install_addons(game: &Path) -> Result<String, String> {
    let addons = install::ensure_addons_dir(game).map_err(|e| format!("Cannot create the AddOns folder: {e}"))?;
    let rep = install::install(&Embedded, &addons, platform::host_rules().fold_case, None)
        .map_err(|e| format!("The addon could not be installed: {e}"))?;
    let created = dataaddon::ensure_empty(&dataaddon::data_dir(&addons), &carried().interface)
        .map_err(|e| format!("The member list folder could not be written: {e}"))?;
    let mut line = format!("Addon ForeverFriends {}: {}.", rep.version, rep.action);
    if created
        || matches!(
            rep.action,
            install::Action::Installed | install::Action::Updated | install::Action::Repaired
        )
    {
        line.push_str(" Restart the game once so that it loads it.");
    }
    Ok(line)
}

/// The loop's view of this PC.
struct Live<'a> {
    client: Client<'a>,
    clock: &'a dyn Clock,
    procs: &'a dyn ProcessSource,
    game: PathBuf,
    names: Vec<String>,
    data: PathBuf,
    iface: String,
    log: &'a Logger,
}

fn running_by(procs: &dyn ProcessSource, names: &[String]) -> (Option<&'static str>, usize) {
    let seen = procs.processes();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    (gamefind::running_by(&seen, &names, &platform::host_rules()), seen.len())
}

impl World for Live<'_> {
    fn now(&self) -> i64 {
        self.clock.now_unix()
    }
    fn running(&mut self) -> bool {
        running_by(self.procs, &self.names).0.is_some()
    }
    fn read(&mut self) -> Snapshot {
        savedvars::read(&self.game)
    }
    fn sync(&mut self, req: &SyncRequest) -> (SyncResponse, Answer) {
        self.client.sync(req)
    }
    fn roster_hash(&mut self) -> String {
        dataaddon::hash(&self.data)
    }
    fn write_roster(&mut self, r: &Roster, now: i64) -> io::Result<()> {
        dataaddon::write(&self.data, r, &self.iface, now)
    }
    fn log(&mut self, line: &str) {
        self.log.log(format_args!("{line}"));
    }
}

fn run(c: &mut Ctx<'_>) -> u8 {
    let (cfg, store) = match (c.dir.load(), c.dir.open_store()) {
        (Ok(cfg), Ok(store)) if !cfg.device.is_empty() && !cfg.member.is_empty() && cfg.pending.is_none() => {
            (cfg, store)
        }
        _ => {
            say!(c, "This PC is not linked. Run setup first.");
            return 1;
        }
    };
    let _lock = match instance::try_acquire(&c.dir.path(LOCK_FILE)) {
        Ok(l) => l,
        Err(LockError::Held) => {
            say!(c, "The companion is already running.");
            return 0;
        }
        Err(e) => {
            say!(c, "{e}");
            return 1;
        }
    };
    if store.snapshot().revoked {
        say!(
            c,
            "This PC is no longer linked to the site. Run setup to link it again."
        );
        return 0;
    }
    let (key, origin) = match (c.dir.load_key(), parse_origin(&cfg.hub)) {
        (Ok(k), Ok(o)) => (k, o),
        _ => {
            say!(c, "The saved key or site address is unusable. Run setup again.");
            return 1;
        }
    };
    let log = Logger::new(c.dir.path(LOG_FILE), LOG_MAX, c.clock.clone());
    let game = PathBuf::from(&cfg.game);
    match install_addons(&game) {
        Ok(line) | Err(line) => log.log(format_args!("{line}")),
    }
    let ua = user_agent();
    let mut w = Live {
        client: Client {
            origin: &origin,
            device: &cfg.device,
            key: &key,
            seq: &store,
            transport: c.transport,
            user_agent: &ua,
        },
        clock: &*c.clock,
        procs: c.procs,
        names: platform::game_dir_names(&game),
        data: dataaddon::data_dir(&install::addons_dir(&game)),
        game,
        iface: carried().interface,
        log: &log,
    };
    log.log(format_args!("companion {} started", forever_friends_core::version()));
    say!(c, "Running. The log is {}.", c.dir.path(LOG_FILE).display());
    let mut s = Syncer::new(&store);
    let _ = s.run(&mut w, c.sleeper);
    log.log(format_args!("companion stopped (unlinked: {})", s.revoked()));
    if s.revoked() {
        say!(c, "The site no longer knows this PC. Run setup to link it again.");
    }
    0
}

fn ago(secs: i64) -> String {
    let (n, unit) = [
        (86_400 * 2, 86_400, "days"),
        (7200, 3600, "hours"),
        (120, 60, "minutes"),
    ]
    .into_iter()
    .find(|(from, _, _)| secs >= *from)
    .map_or((secs, "seconds"), |(_, per, unit)| (secs / per, unit));
    format!("{n} {unit} ago")
}

fn shown(game: &Path, p: &Path) -> String {
    let rel = p.strip_prefix(game).unwrap_or(p).display();
    if p.exists() {
        rel.to_string()
    } else {
        format!("{rel} (missing)")
    }
}

fn status(c: &mut Ctx<'_>) -> u8 {
    say!(
        c,
        "Forever Friends companion {}, carrying ForeverFriends {}",
        forever_friends_core::version(),
        carried().version
    );
    say!(c, "Settings: {}", c.dir_path.display());
    let cfg = c.dir.load().unwrap_or_else(|e| {
        say!(c, "The settings cannot be read: {e}");
        Config::default()
    });
    let st = c.dir.open_store().map(|s| s.snapshot()).unwrap_or_default();
    let now = c.clock.now_unix();
    let link = match &cfg.pending {
        _ if cfg.device.is_empty() => "not linked; run setup".to_owned(),
        Some(p) => format!("waiting for Link on {} (code {}); run setup to go on", cfg.hub, p.code),
        None if st.revoked => format!("no longer linked to {} (removed on the site); run setup", cfg.hub),
        None => format!(
            "linked to {} as {}; this PC is called {}",
            cfg.hub, cfg.member, cfg.device_name
        ),
    };
    say!(c, "Link: {link}");
    let heard = match st.heard {
        0 => "never".to_owned(),
        t => format!("{} ({})", format_utc(t), ago(now - t)),
    };
    say!(c, "Last answer from the site: {heard}");
    if cfg.game.is_empty() {
        say!(c, "Game folder: not set; run setup");
    } else {
        game_status(c, Path::new(&cfg.game), now);
    }
    let unit = c.unit_dir.join(UNIT);
    let state = |r: Result<String, String>| r.unwrap_or_else(|e| if e.is_empty() { "unknown".into() } else { e });
    let active = state((c.systemctl)(&["--user", "is-active", UNIT]));
    let enabled = state((c.systemctl)(&["--user", "is-enabled", UNIT]));
    let file = if unit.exists() {
        unit.display().to_string()
    } else {
        "not installed".into()
    };
    say!(c, "Service {UNIT}: {active}, {enabled} (unit file: {file})");
    say!(c, "Log: {}", c.dir.path(LOG_FILE).display());
    0
}

fn game_status(c: &mut Ctx<'_>, game: &Path, now: i64) {
    let names = platform::game_dir_names(game);
    say!(
        c,
        "Game folder: {}{}",
        game.display(),
        if game.is_dir() { "" } else { " (MISSING)" }
    );
    if let Some(real) = names.get(1) {
        say!(c, "  real path: {real}");
    }
    let addons = install::addons_dir(game);
    let wtf = pathx::resolve_ci(game, &["WTF", "Account"]);
    say!(c, "  spelled on disk: {}, {}", shown(game, &addons), shown(game, &wtf));
    let dir = install::addon_dir(&addons);
    let installed = std::fs::read(pathx::resolve_ci(&dir, &["ForeverFriends.toc"]))
        .ok()
        .and_then(|b| install::parse_toc(&b).ok());
    let addon = match installed {
        _ if install::is_link(&dir, platform::host_rules().fold_case) => "a link, left alone".to_owned(),
        Some(t) => format!("installed, version {}", t.version),
        None => "not installed (run starts by installing it)".to_owned(),
    };
    say!(c, "Addon ForeverFriends: {addon}");
    let data = dataaddon::data_dir(&addons);
    let list = if dataaddon::hash(&data).is_empty() {
        "not written yet"
    } else {
        "present"
    };
    say!(c, "Member list ({}): {list}", shown(game, &data));
    let snap = savedvars::read(game);
    say!(
        c,
        "SavedVariables: {} file(s), {} character(s)",
        snap.files.len(),
        snap.characters.len()
    );
    for f in &snap.files {
        let written = std::fs::metadata(game.join(&f.path))
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .and_then(|d| i64::try_from(d.as_secs()).ok())
            .map_or_else(|| "unknown".into(), |t| ago(now - t));
        let problem = f
            .problem
            .as_ref()
            .map(|p| format!("; cannot use it: {p}"))
            .unwrap_or_default();
        say!(c, "  {}: written {written}{problem}", f.path);
    }
    match running_by(c.procs, &names) {
        (Some(rule), _) => say!(c, "Game running: yes (rule: {rule})"),
        (None, seen) => say!(
            c,
            "Game running: no ({seen} processes seen). If the game is running now, detection does not work here \
             yet; everything else does. See \"Verify on a Steam Deck\" in the companion app's README."
        ),
    }
}

/// systemd unescapes `\` and `"` inside quotes and expands `%` and `$`.
fn quote(p: &Path) -> String {
    let s = p
        .display()
        .to_string()
        .replace('\\', r"\\")
        .replace('"', "\\\"")
        .replace('%', "%%")
        .replace('$', "$$");
    format!("\"{s}\"")
}

fn service_install(c: &mut Ctx<'_>) -> u8 {
    // docs/CONTRACT.md §3.1 step 4: the autostart is registered only once the PC is linked.
    let linked = matches!((c.dir.load(), c.dir.open_store()), (Ok(cfg), Ok(st)) if is_linked(&cfg, &st));
    if !linked {
        say!(c, "This PC is not linked. Run setup first.");
        return 1;
    }
    let unit = format!(
        "[Unit]\nDescription=Forever Friends companion\n\n[Service]\nExecStart={} run --config-dir {}\n\
         Restart=on-failure\nRestartSec=300\n\n[Install]\nWantedBy=default.target\n",
        quote(&c.exe),
        quote(&c.dir_path)
    );
    let path = c.unit_dir.join(UNIT);
    if let Err(e) = atomic_file::write(&path, unit.as_bytes(), 0o755, 0o644) {
        say!(c, "Cannot write {}: {e}", path.display());
        return 1;
    }
    for args in [
        &["--user", "daemon-reload"][..],
        &["--user", "enable", UNIT],
        &["--user", "restart", UNIT],
    ] {
        if let Err(e) = (c.systemctl)(args) {
            say!(c, "systemctl {} failed: {e}", args.join(" "));
            return 1;
        }
    }
    say!(
        c,
        "Service {UNIT} installed and started; it starts again whenever this user logs in."
    );
    0
}

fn service_remove(c: &mut Ctx<'_>) {
    let path = c.unit_dir.join(UNIT);
    if !path.exists() {
        return;
    }
    let _ = (c.systemctl)(&["--user", "disable", "--now", UNIT]);
    let _ = std::fs::remove_file(&path);
    let _ = (c.systemctl)(&["--user", "daemon-reload"]);
    say!(c, "Service {UNIT} stopped and removed.");
}

fn remove(c: &mut Ctx<'_>, o: &Opts) -> u8 {
    let prompt = "This unlinks this PC and removes the service, the addon folders ForeverFriends and \
                  ForeverFriendsData and the companion's settings. Type yes to go on";
    if !o.yes && !ask(c, prompt, "").is_some_and(|a| a.eq_ignore_ascii_case("yes")) {
        return 0;
    }
    service_remove(c);
    let lock = match instance::try_acquire(&c.dir.path(LOCK_FILE)) {
        Err(LockError::Held) => {
            say!(c, "The companion is still running; stop it and run this again.");
            return 1;
        }
        l => l.ok(),
    };
    let cfg = c.dir.load().unwrap_or_default();
    if !cfg.device.is_empty() {
        let ua = user_agent();
        let gone = match (c.dir.open_store(), c.dir.load_key(), parse_origin(&cfg.hub)) {
            (Ok(store), Ok(key), Ok(origin)) => {
                let client = Client {
                    origin: &origin,
                    device: &cfg.device,
                    key: &key,
                    seq: &store,
                    transport: c.transport,
                    user_agent: &ua,
                };
                matches!(client.unlink().outcome, Outcome::Ok | Outcome::Unlinked)
            }
            _ => false,
        };
        if !gone {
            say!(
                c,
                "The site could not be asked to forget this PC: remove it on your profile there."
            );
        }
    }
    if !cfg.game.is_empty() {
        let addons = install::addons_dir(Path::new(&cfg.game));
        let names = [install::ADDON_NAME, dataaddon::FOLDER_NAME];
        for line in install::remove(&addons, platform::host_rules().fold_case, &names) {
            say!(c, "{line}");
        }
    }
    drop(lock);
    let files = app_log::files(&c.dir.path(LOG_FILE));
    for f in files
        .iter()
        .cloned()
        .chain([CONFIG_FILE, STATE_FILE, KEY_FILE, STOP_FILE, LOCK_FILE].map(|n| c.dir.path(n)))
    {
        let _ = std::fs::remove_file(f);
    }
    let _ = std::fs::remove_dir(&c.dir_path);
    say!(
        c,
        "Removed. The program itself stays at {}; delete it if you like.",
        c.exe.display()
    );
    0
}

#[cfg(test)]
mod tests;
