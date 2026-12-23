//! `docs/CONTRACT.md` §3.4: the `foreverfriends:` link and what the app does with it. Reading the
//! link is pure ([`parse`], checks 1 to 3); [`redeem`] sends the one-time code with a new key and
//! polls until the hub has seen that key sign (the PC then holds an *unfinished* link: a device
//! and no member); [`confirm`] is That's me and [`forget`] is Undo.
//!
//! The code lives in a [`Code`] and in an [`Attempt`], in memory only: it is in no file, no log
//! line and no `Debug` output, and it goes when the attempt is dropped (check 8).
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::clock::Cancelled;
use crate::config::{CONFIG_FILE, Config, ConfigDir, KEY_FILE, Pending, STATE_FILE, Store};
use crate::gamefind;
use crate::hub::{self, Client, Outcome, SeqError, SeqStore, parse_origin};
use crate::key::{DeviceKey, KeyError, KeySource};
use crate::link::{self, cut_name};
use crate::pathx::{self, Style};
use crate::service;
use std::fmt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;
use url::{Host, Url};

/// What the member reads when a link is refused by checks 2 or 3.
pub const INVALID: &str = "This link is not valid.";
/// What the member reads when the link's `v` is not 1.
pub const NEEDS_NEWER: &str = "This link needs a newer Forever Friends. Update it, then press Connect this PC again.";
/// What the member reads on 410, and when the question went unanswered for ten minutes.
pub const EXPIRED: &str = "This link has expired or was already used. On the site, press Connect this PC again.";
/// Appended to a failure when the hub could not be asked to forget the device it made.
pub const NOT_FORGOTTEN: &str = "The site could not be asked to forget this PC: remove it on your profile there.";
/// Seconds a code lives, and the longest the status poll goes on.
pub const LIFETIME_SECS: i64 = 600;

const POLL: Duration = Duration::from_secs(5);
const LONGEST_LINK: usize = 512;

/// The one-time code. No derived `Debug`, and the text is not public.
#[derive(Clone)]
pub struct Code(String);

impl Code {
    pub(crate) fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Code(..)")
    }
}

/// A link that passed checks 2 and 3.
#[derive(Debug, Clone)]
pub struct Link {
    /// The hub's origin as it is shown and used: `https://host[:port]`, lowercase ASCII.
    pub origin: String,
    /// The code, to be held in memory only.
    pub code: Code,
}

/// What the arguments after the program's path came to.
#[derive(Debug, Clone)]
pub enum Parsed {
    /// No argument is a link: check 1 does not apply, the launch is an ordinary one.
    NotALink,
    /// A link that checks 1 to 3 refuse: [`INVALID`].
    Invalid,
    /// A shape with a `v` other than 1: [`NEEDS_NEWER`].
    NeedsNewer,
    /// A link to ask about.
    Link(Link),
}

fn is_link(arg: &str) -> bool {
    arg.as_bytes()
        .get(..15)
        .is_some_and(|p| p.eq_ignore_ascii_case(b"foreverfriends:"))
}

/// Checks 1 to 3. Nothing is looked up and nothing is sent: every refusal is decided on the text.
pub fn parse(args: &[String]) -> Parsed {
    if !args.iter().any(|a| is_link(a)) {
        return Parsed::NotALink;
    }
    // A link beside another argument is what a link breaking out of the registry's quoted "%1" looks like.
    match args {
        [one] => parse_one(one).unwrap_or(Parsed::Invalid),
        _ => Parsed::Invalid,
    }
}

fn parse_one(arg: &str) -> Option<Parsed> {
    if arg.len() > LONGEST_LINK || !arg.bytes().all(|b| (0x21..=0x7e).contains(&b) && b != b'#') {
        return None;
    }
    let (action, query) = arg.get(15..)?.strip_prefix("//")?.split_once('?')?;
    if action != "connect" && action != "connect/" {
        return None;
    }
    let (mut v, mut hub, mut code) = (Vec::new(), Vec::new(), Vec::new());
    for (k, val) in url::form_urlencoded::parse(query.as_bytes()) {
        match &*k {
            "v" => v.push(val),
            "hub" => hub.push(val),
            "code" => code.push(val),
            _ => {}
        }
    }
    let [v] = v.as_slice() else { return None };
    if v != "1" {
        return Some(Parsed::NeedsNewer);
    }
    let ([hub], [code]) = (hub.as_slice(), code.as_slice()) else {
        return None;
    };
    if code.len() != 32 || !code.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
        return None;
    }
    Some(Parsed::Link(Link {
        origin: hub_origin(hub)?,
        code: Code(code.to_string()),
    }))
}

/// Check 3: the hub's origin by §3's rule, `https` only, a DNS name, shown as it will be used.
/// The `url` crate lowercases, converts an IDN to `xn--` and drops `:443`; what it accepts as a
/// domain is then narrowed to letters, digits, `-` and `.`, so no look-alike letter and no number
/// written in an odd way (`0x7f.1`) gets through as a name.
fn hub_origin(raw: &str) -> Option<String> {
    let rest = raw
        .get(..8)
        .filter(|p| p.eq_ignore_ascii_case("https://"))
        .and(raw.get(8..))?;
    let odd = |c: char| matches!(c, '/' | '?' | '#' | '@' | '\\') || c.is_whitespace() || c.is_control();
    if rest.chars().any(odd) {
        return None;
    }
    parse_origin(raw).ok()?;
    let url = Url::parse(raw).ok()?;
    let Some(Host::Domain(d)) = url.host() else { return None };
    let d = d.strip_suffix('.').unwrap_or(d);
    let name_ok = d.bytes().all(|b| matches!(b, b'a'..=b'z' | b'0'..=b'9' | b'.' | b'-'));
    if d.is_empty() || d == "localhost" || d.split('.').any(str::is_empty) || !name_ok {
        return None;
    }
    Some(match url.port() {
        Some(p) => format!("https://{d}:{p}"),
        None => format!("https://{d}"),
    })
}

/// One press of Connect: everything Try again sends again. Dropping it drops the code and the key.
pub struct Attempt {
    origin: String,
    code: Code,
    key: DeviceKey,
    /// Unix time the link reached the app; the question and Try again expire ten minutes after it.
    pub arrived: i64,
}

impl fmt::Debug for Attempt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Attempt(..)")
    }
}

impl Attempt {
    /// Take the link and make this attempt's key; a retry must send the same one.
    pub fn new(keys: &dyn KeySource, link: Link, arrived: i64) -> Result<Self, KeyError> {
        Ok(Self {
            origin: link.origin,
            code: link.code,
            key: DeviceKey::from_seed(&keys.new_seed()?),
            arrived,
        })
    }

    /// The hub this attempt asks.
    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// Why [`redeem`] did not link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// No usable answer to the redemption; the same [`Attempt`] may be sent again.
    Retry(String),
    /// Over; the text is for the member.
    Final(String),
    /// The sleeper was cancelled and nothing is left on the hub or on this PC.
    Cancelled,
}

/// Rule 6 of check 6: the text when this PC is linked, `None` when a link may go on.
pub fn already_linked(cfg: &Config, store: &Store, origin: &str) -> Option<String> {
    if !service::is_linked(cfg, store) {
        return None;
    }
    let stored = hub_origin(&cfg.hub).unwrap_or_else(|| cfg.hub.clone());
    Some(if stored == origin {
        format!("This PC is already connected to {stored} as {}.", cfg.member)
    } else {
        format!(
            "This PC is connected to {stored}. The link was for {origin}. To connect it to another site, \
             remove this PC on your profile on {stored} first."
        )
    })
}

/// A link from the site that That's me has not confirmed: a device and no member, no code shown.
pub fn unfinished(cfg: &Config) -> bool {
    cfg.pending.as_ref().is_some_and(|p| p.code.is_empty())
}

/// Sequence numbers in memory: undoing must work when the disk is what failed. It starts far above
/// what ten minutes of status checks use, because §3.2 wants a new number for every request.
struct Counter(AtomicU64);

impl SeqStore for Counter {
    fn reserve(&self) -> Result<u64, SeqError> {
        Ok(self.0.fetch_add(1, Ordering::SeqCst) + 1)
    }
    fn adopt(&self, last: u64) -> Result<(), SeqError> {
        self.0.store(last, Ordering::SeqCst);
        Ok(())
    }
}

/// §3.1's unlink; true when the hub took it or says it no longer knows the device.
fn undo(env: &link::Env<'_>, origin: &str, device: &str, key: &DeviceKey) -> bool {
    let client = Client {
        origin,
        device,
        key,
        seq: &Counter(AtomicU64::new(1000)),
        transport: env.transport,
        user_agent: env.user_agent,
    };
    matches!(client.unlink().outcome, Outcome::Ok | Outcome::Unlinked)
}

fn delete_files(dir: &ConfigDir) {
    for f in [CONFIG_FILE, STATE_FILE, KEY_FILE] {
        let _ = std::fs::remove_file(dir.path(f));
    }
}

/// Undo: ask the hub to forget the stored device, then delete config, state and key. True when
/// the hub confirmed (answered or said 401), or when there was no device to ask about.
pub fn forget(env: &link::Env<'_>, dir: &ConfigDir) -> bool {
    let confirmed = match (dir.load(), dir.load_key()) {
        (Ok(cfg), _) if cfg.device.is_empty() => true,
        (Ok(cfg), Ok(key)) => undo(env, &cfg.hub, &cfg.device, &key),
        _ => false,
    };
    delete_files(dir);
    confirmed
}

/// Every failure after the 200 ends here: the device is undone with what is in memory, the files
/// go, and a hub that could not be asked is named in the text.
fn abort(env: &link::Env<'_>, dir: &ConfigDir, at: &Attempt, device: &str, why: Failure) -> Failure {
    let confirmed = undo(env, &at.origin, device, &at.key);
    delete_files(dir);
    match (confirmed, why) {
        (true, f) => f,
        (false, Failure::Cancelled) => Failure::Final(NOT_FORGOTTEN.to_owned()),
        (false, Failure::Retry(t) | Failure::Final(t)) => Failure::Final(format!("{t} {NOT_FORGOTTEN}")),
    }
}

fn clean(error: &str) -> String {
    let text: String = error.chars().filter(|c| !c.is_control()).take(200).collect();
    if text.trim().is_empty() {
        "The site refused this PC.".to_owned()
    } else {
        text
    }
}

/// Connect, and Try again with the same `at`: send the code, store the unfinished link, and poll
/// until the hub says the key is linked. `Ok` is the member's name from that signed answer; the
/// member has not said That's me, so nothing syncs. Cancelling is only through the sleeper.
pub fn redeem(env: &link::Env<'_>, dir: &ConfigDir, at: &Attempt, device_name: &str) -> Result<String, Failure> {
    // The app may have been told to stop while it waited for its turn: nothing is sent then.
    env.sleeper
        .sleep(Duration::ZERO)
        .map_err(|Cancelled| Failure::Cancelled)?;
    let (mut cfg, store) = match (dir.load(), dir.open_store()) {
        (Ok(cfg), Ok(store)) => (cfg, store),
        (Err(e), _) | (_, Err(e)) => return Err(Failure::Final(format!("The saved settings cannot be read: {e}"))),
    };
    if let Some(text) = already_linked(&cfg, &store, &at.origin) {
        return Err(Failure::Final(text));
    }
    if unfinished(&cfg) {
        // An earlier crash, or an Undo that was quicker than its own answer. Retry keeps the code alive.
        let confirmed = forget(env, dir);
        cfg = dir.load().unwrap_or_default();
        if !confirmed {
            return Err(Failure::Retry(NOT_FORGOTTEN.to_owned()));
        }
    } else if cfg.pending.take().is_some() {
        // Check 7: a link by hand is forgotten here; its device expires on the hub.
        let _ = dir.save(cfg.clone());
    }
    let name = cut_name(device_name);
    let (device, ans) = hub::redeem_code(
        env.transport,
        &at.origin,
        env.user_agent,
        &name,
        &at.key.public_b64(),
        at.code.text(),
    );
    match ans.status {
        200 if !device.is_empty() => {}
        400 => return Err(Failure::Final(clean(&ans.error))),
        410 => return Err(Failure::Final(EXPIRED.to_owned())),
        429 => {
            return Err(Failure::Final(
                "Too many tries from this network; try again in a few minutes.".to_owned(),
            ));
        }
        _ => return Err(Failure::Retry(format!("Could not reach {}.", at.origin))),
    }
    let expires = env.clock.now_unix().saturating_add(LIFETIME_SECS);
    cfg.hub = at.origin.clone();
    cfg.device = device.clone();
    cfg.device_name = name;
    cfg.member = String::new();
    cfg.pending = Some(Pending {
        code: String::new(),
        expires_unix: expires,
        interval_sec: 5,
    });
    // The state is reset last: a revoked state beside the old member must never look linked.
    let stored = dir
        .save_key(&at.key)
        .and_then(|()| dir.save(cfg))
        .and_then(|()| store.reset());
    if let Err(e) = stored {
        let why = Failure::Final(format!("The settings could not be saved: {e}"));
        return Err(abort(env, dir, at, &device, why));
    }
    let client = Client {
        origin: &at.origin,
        device: &device,
        key: &at.key,
        seq: &store,
        transport: env.transport,
        user_agent: env.user_agent,
    };
    loop {
        let (st, ans) = client.link_status();
        let why = match ans.status {
            200 if ans.outcome == Outcome::Ok && st.linked => return Ok(st.member),
            401 => "The site did not accept this PC; press Connect this PC again.".to_owned(),
            400 => clean(&ans.error),
            _ if env.clock.now_unix() >= expires => format!("Could not reach {}.", at.origin),
            _ => {
                env.sleeper
                    .sleep(POLL)
                    .map_err(|Cancelled| abort(env, dir, at, &device, Failure::Cancelled))?;
                continue;
            }
        };
        return Err(abort(env, dir, at, &device, Failure::Final(why)));
    }
}

/// That's me: the addon is installed when there is a game folder, and only then the member's name
/// goes in and the pending mark goes, so that a failed install leaves the link unfinished for
/// [`forget`]. The game folder stays only when it is still a game folder. `Ok(false)` means the
/// folder is still to be asked for. Nothing before this call syncs or installs.
pub fn confirm(dir: &ConfigDir, member: &str, game: &str) -> Result<bool, String> {
    let unread = |e: crate::config::ConfigError| format!("The saved settings cannot be read: {e}");
    let mut cfg = dir.load().map_err(unread)?;
    if cfg.device.is_empty() {
        return Err("This PC is no longer connected. Press Connect this PC on the site again.".to_owned());
    }
    let is_dir = |p: &str| pathx::is_dir_ci(Path::new(p));
    cfg.game = gamefind::normalize(Style::host(), game, &is_dir).unwrap_or_default();
    let found = !cfg.game.is_empty();
    if found {
        service::install_addons(Path::new(&cfg.game))?;
    }
    cfg.member = member.to_owned();
    cfg.pending = None;
    dir.save(cfg).map_err(|e| format!("Cannot save the settings: {e}"))?;
    Ok(found)
}

#[cfg(test)]
#[path = "connect_tests.rs"]
mod tests;
