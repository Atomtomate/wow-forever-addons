//! What a running companion does, shared by the headless program and the tray app: install the
//! carried addon, sync until stopped, and tell the caller what the hub said.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::app_log::Logger;
use crate::clock::{Clock, Sleeper};
use crate::config::{Config, ConfigDir, LOCK_FILE, LOG_FILE, Store};
use crate::dataaddon;
use crate::gamefind::{self, ProcessSource};
use crate::hub::{Answer, Client, OriginError, Outcome, parse_origin};
use crate::install::{self, embedded::Embedded};
use crate::instance::{self, LockError};
use crate::link::{self, LinkError};
use crate::pathx::{self, Style};
use crate::platform;
use crate::savedvars::{self, Snapshot};
use crate::syncer::{Syncer, World};
use crate::transport::Transport;
use crate::wire::{InGame, Roster, SyncRequest, SyncResponse};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const LOG_MAX: u64 = 256 << 10;

/// Everything [`run`] takes from outside.
pub struct Env<'a> {
    /// The config folder.
    pub dir: &'a ConfigDir,
    /// The way to the hub.
    pub transport: &'a dyn Transport,
    /// The time.
    pub clock: Arc<dyn Clock>,
    /// The wait between ticks; cancelling it stops [`run`].
    pub sleeper: &'a dyn Sleeper,
    /// The running programs.
    pub procs: &'a dyn ProcessSource,
}

/// What [`run`] tells its caller while it goes.
pub enum Event<'a> {
    /// The loop is about to start.
    Running,
    /// The hub answered a sync: the member list now known (the last one sent) and who is in game,
    /// `None` when the hub does not say.
    Synced {
        /// The member list.
        roster: &'a Roster,
        /// Who is in game.
        in_game: Option<&'a [InGame]>,
    },
}

/// Why [`run`] returned.
#[derive(Debug, PartialEq, Eq)]
pub enum Stopped {
    /// This PC is not linked, or its link is not finished.
    NotLinked,
    /// Another program on this PC holds the lock.
    AlreadyRunning,
    /// The site had removed this PC before this run began.
    Unlinked,
    /// The site said, during this run, that it no longer knows this PC.
    Removed,
    /// The sleeper was cancelled.
    Cancelled,
    /// Something in the saved settings or the lock cannot be used; the text says what.
    Unusable(String),
}

/// The contract's `User-Agent`.
pub fn user_agent() -> String {
    format!("ForeverFriendsCompanion/{}", crate::version())
}

/// The addon this build carries.
pub fn carried() -> install::Toc {
    install::read_toc(&Embedded).unwrap_or_default()
}

/// D7 job 1: put the carried addon and an empty member list in place, or update them. The line
/// is for the member.
pub fn install_addons(game: &Path) -> Result<String, String> {
    let folder = install::addons_dir(game).display().to_string();
    let addons = install::ensure_addons_dir(game).map_err(|e| format!("Cannot create the folder {folder}: {e}"))?;
    let rep = install::install(&Embedded, &addons, platform::host_rules().fold_case, None)
        .map_err(|e| format!("The addon could not be installed in {folder}: {e}"))?;
    let created = dataaddon::ensure_empty(&dataaddon::data_dir(&addons), &carried().interface)
        .map_err(|e| format!("The member list could not be written in {folder}: {e}"))?;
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

/// Whether the game runs, by which rule, and how many processes were seen.
pub fn running_by(procs: &dyn ProcessSource, names: &[String]) -> (Option<&'static str>, usize) {
    let seen = procs.processes();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    (gamefind::running_by(&seen, &names, &platform::host_rules()), seen.len())
}

/// Whether the saved settings describe a finished link that the site has not removed.
pub fn is_linked(cfg: &Config, store: &Store) -> bool {
    cfg.linked() && !store.snapshot().revoked
}

/// The code the member approves on the site while [`set_up`] waits.
pub struct Code {
    /// The code, cleaned for showing.
    pub code: String,
    /// The page of the site to open while logged in.
    pub url: String,
    /// Minutes the code lasts.
    pub minutes: i64,
}

/// What [`set_up`] did.
pub struct Done {
    /// The member this PC is linked to.
    pub member: String,
    /// False when the PC was linked to this site already.
    pub linked_now: bool,
    /// What the addon install did, one line for the member.
    pub addon: String,
}

/// Why [`set_up`] stopped. The texts are the technical ones; a caller words what to do next.
#[derive(Debug, thiserror::Error)]
pub enum SetUpError {
    /// The folder is not the game's `_forever_` folder.
    #[error("That is not the game's _forever_ folder (it holds Interface and WTF).")]
    Game,
    /// The site address is not usable.
    #[error("{0}")]
    Address(OriginError),
    /// The code ran out or was declined.
    #[error("The code expired or was declined.")]
    Expired,
    /// The link failed for another reason.
    #[error("{0}")]
    Link(LinkError),
    /// The settings or the addon install failed.
    #[error("{0}")]
    Failed(String),
}

fn link_failed(e: LinkError) -> SetUpError {
    match e {
        LinkError::Expired => SetUpError::Expired,
        e => SetUpError::Link(e),
    }
}

/// Everything setup does without asking anything: check the address and the folder, install the
/// addon, and link the PC (`docs/CONTRACT.md` §3.1: resume or start a link, hand the code to
/// `on_code`, wait for the member). A PC already linked to this site is not linked again.
pub fn set_up(
    env: &link::Env<'_>,
    dir: &ConfigDir,
    hub: &str,
    game: &str,
    name: &str,
    on_code: &mut dyn FnMut(&Code),
) -> Result<Done, SetUpError> {
    let unread = |e: &dyn std::fmt::Display| SetUpError::Failed(format!("The saved settings cannot be read: {e}"));
    let (mut cfg, store) = match (dir.load(), dir.open_store()) {
        (Ok(cfg), Ok(store)) => (cfg, store),
        (Err(e), _) | (_, Err(e)) => return Err(unread(&e)),
    };
    let hub = parse_origin(hub).map_err(SetUpError::Address)?;
    let is_dir = |p: &str| pathx::is_dir_ci(Path::new(p));
    cfg.game = gamefind::normalize(Style::host(), game, &is_dir).ok_or(SetUpError::Game)?;
    let addon = install_addons(Path::new(&cfg.game)).map_err(SetUpError::Failed)?;
    dir.save(cfg.clone())
        .map_err(|e| SetUpError::Failed(format!("Cannot save the settings: {e}")))?;
    if is_linked(&cfg, &store) && cfg.hub == hub && dir.load_key().is_ok() {
        return Ok(Done {
            member: cfg.member,
            linked_now: false,
            addon,
        });
    }
    let p = match link::resume(&cfg, &hub, env.clock.now_unix()) {
        Some(p) => p,
        None => link::start(env, dir, &store, &hub, name).map_err(link_failed)?,
    };
    let code: String = p
        .code
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    on_code(&Code {
        url: format!("{hub}/companion/link?code={code}"),
        code,
        minutes: (p.expires_unix - env.clock.now_unix() + 59) / 60,
    });
    let (cfg, key) = match (dir.load(), dir.load_key()) {
        (Ok(cfg), Ok(key)) => (cfg, key),
        (Err(e), _) | (_, Err(e)) => return Err(unread(&e)),
    };
    let client = Client {
        origin: &hub,
        device: &cfg.device,
        key: &key,
        seq: &store,
        transport: env.transport,
        user_agent: env.user_agent,
    };
    let member = link::wait(env, &client, dir, &p).map_err(link_failed)?;
    Ok(Done {
        member,
        linked_now: true,
        addon,
    })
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
    on: &'a mut dyn FnMut(Event<'_>),
    roster: Option<Roster>,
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
        // Until the hub has sent a list in this run, ask for it, whatever the file holds.
        let mut asked = req.clone();
        if self.roster.is_none() {
            asked.roster_etag.clear();
        }
        let (resp, answer) = self.client.sync(&asked);
        if answer.outcome == Outcome::Ok {
            if let Some(r) = &resp.roster {
                self.roster = Some(r.clone());
            }
            if let Some(roster) = &self.roster {
                (self.on)(Event::Synced {
                    roster,
                    in_game: resp.in_game.as_deref(),
                });
            }
        }
        (resp, answer)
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

/// Take the lock, install the addon and sync until the sleeper is cancelled or the hub says this
/// PC is no longer linked. The whole of "run" for both programs.
pub fn run(env: &Env<'_>, on: &mut dyn FnMut(Event<'_>)) -> Stopped {
    // A missing file reads as empty, so any error here is a file that exists and cannot be used.
    let (cfg, store) = match (env.dir.load(), env.dir.open_store()) {
        // A PC linked from the site whose game folder is still to be asked for must not sync: the
        // addon folder would be made under the working folder.
        (Ok(cfg), Ok(store)) if cfg.linked() && !cfg.game.is_empty() => (cfg, store),
        (Ok(_), Ok(_)) => return Stopped::NotLinked,
        (Err(e), _) | (_, Err(e)) => return Stopped::Unusable(format!("The saved settings cannot be read: {e}")),
    };
    let _lock = match instance::try_acquire(&env.dir.path(LOCK_FILE)) {
        Ok(l) => l,
        Err(LockError::Held) => return Stopped::AlreadyRunning,
        Err(e) => return Stopped::Unusable(e.to_string()),
    };
    if store.snapshot().revoked {
        return Stopped::Unlinked;
    }
    let (key, origin) = match (env.dir.load_key(), parse_origin(&cfg.hub)) {
        (Ok(k), Ok(o)) => (k, o),
        _ => return Stopped::Unusable("The saved key or site address is unusable. Run setup again.".into()),
    };
    let log = Logger::new(env.dir.path(LOG_FILE), LOG_MAX, env.clock.clone());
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
            transport: env.transport,
            user_agent: &ua,
        },
        clock: &*env.clock,
        procs: env.procs,
        names: platform::game_dir_names(&game),
        data: dataaddon::data_dir(&install::addons_dir(&game)),
        game,
        iface: carried().interface,
        log: &log,
        on,
        roster: None,
    };
    log.log(format_args!("companion {} started", crate::version()));
    (w.on)(Event::Running);
    let mut s = Syncer::new(&store);
    let _ = s.run(&mut w, env.sleeper);
    log.log(format_args!("companion stopped (unlinked: {})", s.revoked()));
    if s.revoked() {
        Stopped::Removed
    } else {
        Stopped::Cancelled
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fake_hub::{FakeClock, FakeHub, FakeSleeper, FixedKeys};
    use crate::platform::NoProcesses;
    use std::cell::RefCell;

    const HUB: &str = "https://hub.test";

    struct Rig {
        tmp: tempfile::TempDir,
        dir: ConfigDir,
        hub: Arc<FakeHub>,
        clock: Arc<FakeClock>,
        sleeper: FakeSleeper,
    }

    impl Rig {
        fn new() -> Self {
            let tmp = tempfile::tempdir().expect("temp");
            let clock = Arc::new(FakeClock::new(1_800_000_000));
            Self {
                dir: ConfigDir::new(tmp.path().join("cfg")),
                hub: Arc::new(FakeHub::new()),
                sleeper: FakeSleeper::new(clock.clone()),
                clock,
                tmp,
            }
        }

        fn game(&self) -> String {
            let game = self.tmp.path().join("_forever_");
            for d in ["Interface", "WTF"] {
                std::fs::create_dir_all(game.join(d)).expect("mkdir");
            }
            game.display().to_string()
        }

        /// `set_up`, with Anna pressing Link at the first poll when `approve` is set.
        fn set_up(&self, hub: &str, game: &str, approve: bool) -> (Result<Done, SetUpError>, Vec<String>) {
            if approve {
                let hub = self.hub.clone();
                self.sleeper.on_poll(move |_| {
                    if let Some(d) = hub.first_device() {
                        hub.approve(&d.code, "Anna");
                    }
                });
            }
            let env = link::Env {
                transport: &*self.hub,
                user_agent: "test",
                clock: &*self.clock,
                sleeper: &self.sleeper,
                keys: &FixedKeys([7; 32]),
            };
            let mut shown = Vec::new();
            let done = set_up(&env, &self.dir, hub, game, "pc", &mut |c| {
                shown.push(format!("{} {}", c.code, c.url));
            });
            (done, shown)
        }

        fn link(&self) {
            self.set_up(HUB, &self.game(), true).0.expect("linked");
        }

        /// Run until the `n`-th sleep, collecting what the events carry.
        fn run(&self, n: usize) -> (Stopped, Vec<String>) {
            self.sleeper.cancel_at(self.sleeper.count() + n);
            let seen = RefCell::new(Vec::new());
            let env = Env {
                dir: &self.dir,
                transport: &*self.hub,
                clock: self.clock.clone(),
                sleeper: &self.sleeper,
                procs: &NoProcesses,
            };
            let stopped = run(&env, &mut |e| match e {
                Event::Running => seen.borrow_mut().push("running".to_owned()),
                Event::Synced { roster, in_game } => {
                    let who = in_game.map(|g| {
                        g.iter()
                            .map(|i| format!("{}/{}", i.member, i.character.as_deref().unwrap_or("-")))
                            .collect::<Vec<_>>()
                            .join(",")
                    });
                    seen.borrow_mut()
                        .push(format!("{} members, in game {who:?}", roster.members.len()));
                    self.hub.set_in_game(r#"[{"member":"Anna","character":"Thrallina"}]"#);
                }
            });
            (stopped, seen.into_inner())
        }
    }

    #[test]
    fn a_first_sync_asks_for_the_list_again_and_a_later_answer_without_it_keeps_it() {
        let r = Rig::new();
        r.link();
        r.hub.set_roster(r#"{"members":[{"name":"Anna","characters":[]}]}"#);
        // One run, two syncs: idle pace is 300 s, a tick is 10 s.
        let (stopped, seen) = r.run(31);
        assert_eq!(stopped, Stopped::Cancelled);
        assert_eq!(
            seen,
            [
                "running",
                "1 members, in game Some(\"\")",
                "1 members, in game Some(\"Anna/Thrallina\")"
            ]
        );
        let bodies = r.hub.sync_bodies();
        assert_eq!(bodies.len(), 2);
        assert!(bodies[0].get("roster_etag").is_none());
        assert_eq!(bodies[1]["roster_etag"], r.hub.etag());
        // A new run holds the list on disk and the state's etag, and still asks again.
        let (_, seen) = r.run(1);
        assert_eq!(seen.len(), 2, "{seen:?}");
        assert!(r.hub.sync_bodies()[2].get("roster_etag").is_none());
    }

    #[test]
    fn set_up_checks_then_installs_then_links_once() {
        let r = Rig::new();
        let game = r.game();
        assert!(matches!(r.set_up("hub", &game, true).0, Err(SetUpError::Address(_))));
        assert!(matches!(r.set_up(HUB, "/nowhere", true).0, Err(SetUpError::Game)));
        assert_eq!(r.hub.count("/api/companion/link"), 0);

        let (done, shown) = r.set_up(HUB, &game, true);
        let done = done.expect("linked");
        assert_eq!((done.member.as_str(), done.linked_now), ("Anna", true));
        assert!(done.addon.contains("Restart the game"), "{}", done.addon);
        assert_eq!(shown, [format!("BCDF-HBCD {HUB}/companion/link?code=BCDF-HBCD")]);
        assert_eq!(r.dir.load().expect("config").game, game);

        let (again, shown) = r.set_up(HUB, &game, true);
        assert!(!again.expect("still linked").linked_now && shown.is_empty());
        assert_eq!(r.hub.count("/api/companion/link"), 1);

        r.hub.remove(&r.dir.load().expect("config").device);
        std::fs::remove_file(r.dir.path(crate::config::KEY_FILE)).expect("remove key");
        assert!(r.set_up(HUB, &game, true).0.expect("linked again").linked_now);
    }

    #[test]
    fn it_stops_for_the_reasons_a_caller_can_tell() {
        assert_eq!(Rig::new().run(1).0, Stopped::NotLinked);
        // settings that exist and cannot be read are not "not linked": the member is told why
        let bad = Rig::new();
        std::fs::create_dir_all(bad.dir.path("")).expect("mkdir");
        std::fs::write(bad.dir.path(crate::config::CONFIG_FILE), b"{").expect("write");
        assert!(matches!(bad.run(1).0, Stopped::Unusable(why) if why.contains("cannot be read")));
        let r = Rig::new();
        r.link();
        let held = instance::try_acquire(&r.dir.path(LOCK_FILE)).expect("lock");
        assert_eq!(r.run(1).0, Stopped::AlreadyRunning);
        drop(held);
        r.hub.remove(&r.dir.load().expect("config").device);
        assert_eq!(r.run(1).0, Stopped::Removed);
        assert_eq!(r.run(1).0, Stopped::Unlinked);
    }
}
