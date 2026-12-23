//! `docs/CONTRACT.md` §3.1: start a link with a new key pair, remember it so a closed window can
//! resume, and poll until the member has approved the code in the browser. The port of Go's
//! `linkflow`.
//!
//! An [`Env`] is made per call from borrowed seams (see the crate docs): the transport, the
//! clock, the sleeper that waits between polls and the source of new keys.
//!
//! Differences from `docs/CONTRACT.md` that follow Go and are listed for the owner:
//! - contract: §3.1 step 4 says every answer other than 200, 400 and 401 is asked again; [`wait`]
//!   also stops on 413 (the hub's [`Outcome::Rejected`] is 400 or 413).
//! - contract: §3.1 says the PC's name is cut to 40 characters; [`start`] counts code points and
//!   trims whitespace only to decide whether to cut, so a name of at most 40 code points is sent
//!   untrimmed.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::clock::{Cancelled, Clock, Sleeper};
use crate::config::{Config, ConfigDir, ConfigError, Pending, Store};
use crate::hub::{self, Answer, Client, Outcome};
use crate::key::{DeviceKey, KeyError, KeySource};
use crate::transport::Transport;
use crate::wire;

/// Everything the flow takes from outside.
#[derive(Clone, Copy)]
pub struct Env<'a> {
    /// The way to the hub.
    pub transport: &'a dyn Transport,
    /// The contract's `User-Agent`, `ForeverFriendsCompanion/<version>`.
    pub user_agent: &'a str,
    /// The time.
    pub clock: &'a dyn Clock,
    /// The wait between polls.
    pub sleeper: &'a dyn Sleeper,
    /// Where new device keys come from.
    pub keys: &'a dyn KeySource,
}

/// Why the flow stopped. The messages are for the member.
#[derive(Debug, thiserror::Error)]
pub enum LinkError {
    /// 429 from the hub or something in front of it.
    #[error("too many tries from this network; try again in a few minutes")]
    Busy,
    /// The code ran out or was declined.
    #[error("the link expired or was declined")]
    Expired,
    /// The hub read the request and refused it.
    #[error("the site refused the request: {0}")]
    Rejected(String),
    /// No usable answer.
    #[error("could not reach the site ({0})")]
    Unreachable(String),
    /// The sleeper was cancelled while waiting.
    #[error("cancelled")]
    Cancelled,
    /// A new key could not be made.
    #[error("{0}")]
    Key(#[from] KeyError),
    /// The config folder could not be read or written.
    #[error("{0}")]
    Config(#[from] ConfigError),
}

impl From<Cancelled> for LinkError {
    fn from(_: Cancelled) -> Self {
        Self::Cancelled
    }
}

/// The link a closed companion left behind, while it has not expired and belongs to the same hub;
/// a new start would only spend the hub's limit on link starts. `now` is unix seconds.
pub fn resume(cfg: &Config, hub: &str, now: i64) -> Option<Pending> {
    let p = cfg.pending.as_ref()?;
    // An empty code is a link made from the site (§3.4) that the member has not confirmed: nothing to show.
    if cfg.hub != hub || cfg.device.is_empty() || p.code.is_empty() || now >= p.expires_unix {
        return None;
    }
    Some(p.clone())
}

/// What `start` keeps of the PC's name: cut to [`wire::MAX_DEVICE_NAME`] code points when the
/// trimmed name is longer, otherwise the name as it is.
pub(crate) fn cut_name(name: &str) -> String {
    let trimmed = name.trim();
    if trimmed.chars().count() > wire::MAX_DEVICE_NAME {
        trimmed.chars().take(wire::MAX_DEVICE_NAME).collect()
    } else {
        name.to_owned()
    }
}

fn reason(a: &Answer) -> String {
    if a.error.is_empty() {
        format!("status {}", a.status)
    } else {
        a.error.clone()
    }
}

/// Make a new key pair, ask the hub for a code and store the key, the device id, the code and the
/// expiry before returning, so that a member who closes the window can resume. The PC's name is
/// cut to what the hub keeps; the hub cleans it. Nothing is written when the hub does not answer
/// with a code.
pub fn start(
    env: &Env<'_>,
    dir: &ConfigDir,
    store: &Store,
    hub: &str,
    device_name: &str,
) -> Result<Pending, LinkError> {
    let key = DeviceKey::from_seed(&env.keys.new_seed()?);
    let name = cut_name(device_name);
    let (out, res) = hub::start_link(env.transport, hub, env.user_agent, &name, &key.public_b64(), "");
    match res.outcome {
        Outcome::Ok => {}
        Outcome::Throttled => return Err(LinkError::Busy),
        Outcome::Rejected => return Err(LinkError::Rejected(res.error)),
        _ => return Err(LinkError::Unreachable(reason(&res))),
    }
    let mut cfg = dir.load()?;
    let p = Pending {
        code: out.user_code,
        expires_unix: env.clock.now_unix().saturating_add(out.expires_in),
        interval_sec: out.interval,
    };
    dir.save_key(&key)?;
    store.reset()?;
    cfg.hub = hub.to_owned();
    cfg.device = out.device;
    cfg.device_name = name;
    cfg.member = String::new();
    cfg.pending = Some(p.clone());
    dir.save(cfg)?;
    Ok(p)
}

/// Ask the hub every interval until the member approved the code, with `client`, the client for
/// the device [`start`] made. Returns the member's name and clears the pending link from the
/// config; [`LinkError::Expired`] when the time ran out or the hub answered 401 (expired or
/// declined), which also clears the link so that the next run starts a new one instead of showing
/// a dead code.
pub fn wait(env: &Env<'_>, client: &Client<'_>, dir: &ConfigDir, p: &Pending) -> Result<String, LinkError> {
    let mut cfg = dir.load()?;
    loop {
        if env.clock.now_unix() >= p.expires_unix {
            return expire(dir, cfg);
        }
        let (st, res) = client.link_status();
        match res.outcome {
            Outcome::Ok if st.linked => {
                cfg.member = st.member.clone();
                cfg.pending = None;
                dir.save(cfg)?;
                return Ok(st.member);
            }
            Outcome::Unlinked => return expire(dir, cfg),
            Outcome::Rejected => return Err(LinkError::Rejected(res.error)),
            // Any other answer is asked again at the same interval until the expiry.
            _ => {}
        }
        env.sleeper.sleep(p.interval())?;
    }
}

fn expire(dir: &ConfigDir, mut cfg: Config) -> Result<String, LinkError> {
    cfg.pending = None;
    dir.save(cfg)?;
    Err(LinkError::Expired)
}
