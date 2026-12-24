use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use super::parse::{ParseError, Table, Value, parse};
use crate::addons;
use crate::pathx::lookup_ci;
use crate::wire::{Addon, Character, MAX_ADDONS, MAX_CHARACTERS, MAX_FIELD_BYTES, MAX_SKILLS, Skill};

/// The version of the §1 file this reader knows; the sync body's version is another number and
/// the two change separately.
pub const FORMAT_VERSION: i64 = 1;

/// The largest file the companion reads, in bytes.
pub const MAX_FILE_BYTES: u64 = 8 << 20;

/// Why one account's file contributed nothing this time. It is read again at the next poll: the
/// client may be in the middle of writing it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// Not the dialect the client writes, or cut off.
    Syntax(ParseError),
    /// No `ForeverFriendsDB` table.
    NoDb,
    /// `version` is not [`FORMAT_VERSION`].
    UnknownVersion,
    /// Larger than [`MAX_FILE_BYTES`].
    TooLarge,
    /// The file could not be opened or read.
    Io(io::ErrorKind),
}

impl Problem {
    /// A short stable name, for logs and for the golden vectors: `syntax`, `nodb`, `version`,
    /// `toolarge` or `io`.
    pub fn kind(&self) -> &'static str {
        match self {
            Problem::Syntax(_) => "syntax",
            Problem::NoDb => "nodb",
            Problem::UnknownVersion => "version",
            Problem::TooLarge => "toolarge",
            Problem::Io(_) => "io",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Syntax(e) => e.fmt(f),
            Problem::NoDb => write!(f, "no ForeverFriendsDB table"),
            Problem::UnknownVersion => write!(f, "unknown format version, this companion reads {FORMAT_VERSION}"),
            Problem::TooLarge => write!(f, "file is larger than {MAX_FILE_BYTES} bytes"),
            Problem::Io(kind) => write!(f, "the file could not be read: {kind}"),
        }
    }
}

impl std::error::Error for Problem {}

/// One account's file as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct File {
    /// Relative to the game folder, with `/`, in the casing the disk has.
    pub path: String,
    /// `"<size>-<modification time in nanoseconds since 1970>"` of the file as it was opened:
    /// changes when the file is rewritten; compared, never interpreted. Empty when the file
    /// could not be opened.
    pub fingerprint: String,
    /// `None` when the file was read and understood.
    pub problem: Option<Problem>,
}

impl File {
    /// Whether the file was read and understood.
    pub fn ok(&self) -> bool {
        self.problem.is_none()
    }
}

/// What the files held at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Snapshot {
    /// Every account's file, sorted by path.
    pub files: Vec<File>,
    /// The merge over every file that was read, as the sync sends it: newest `seen` first, at
    /// most 50, skill names dropped.
    pub characters: Vec<Character>,
    /// The addon list to send (§3.5): of the files that have one, the one with the newest
    /// character `seen`, the earlier path winning a tie. `None` when no file has one.
    pub addons: Option<Vec<Addon>>,
}

/// A character with the raw bytes sorting and merging use.
struct Entry {
    key: Vec<u8>,
    raw_name: Vec<u8>,
    raw_realm: Vec<u8>,
    ch: Character,
}

/// Reads `WTF/Account/*/SavedVariables/ForeverFriends.lua` below the game folder `game_root`.
///
/// Each path component is found case-insensitively (the exact name first, else the first match
/// in sorted order), because under Wine or Proton the folders may be spelled `wtf/account`. `*`
/// matches any entry of `Account`, dot-folders included; a plain file is skipped silently.
///
/// A character present in several files comes from the file where its `seen` is strictly
/// greatest, the earlier path winning a tie. Ties in the final order are broken by the
/// character's key in the file.
pub fn read(game_root: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let mut merged: BTreeMap<Vec<u8>, Entry> = BTreeMap::new();
    let mut listed: Option<(i64, Vec<Addon>)> = None;
    for (rel, full) in find_files(game_root) {
        let (result, fingerprint) = read_one(&full, &|| {});
        let problem = match result {
            Ok((entries, list)) => {
                if let Some(list) = list {
                    let seen = entries.values().map(|e| e.ch.seen).max().unwrap_or(0);
                    if listed.as_ref().is_none_or(|(newest, _)| seen > *newest) {
                        listed = Some((seen, list));
                    }
                }
                for (key, e) in entries {
                    if merged.get(&key).is_none_or(|old| e.ch.seen > old.ch.seen) {
                        merged.insert(key, e);
                    }
                }
                None
            }
            Err(p) => Some(p),
        };
        snap.files.push(File {
            path: rel,
            fingerprint,
            problem,
        });
    }
    let mut all: Vec<Entry> = merged.into_values().collect();
    all.sort_by(|a, b| {
        b.ch.seen
            .cmp(&a.ch.seen)
            .then_with(|| sort_name(a).cmp(&sort_name(b)))
            .then_with(|| a.key.cmp(&b.key))
    });
    all.truncate(MAX_CHARACTERS);
    snap.characters = all.into_iter().map(|e| e.ch).collect();
    snap.addons = listed.map(|(_, list)| list);
    snap
}

fn sort_name(e: &Entry) -> Vec<u8> {
    let mut v = e.raw_name.clone();
    v.push(0);
    v.extend_from_slice(&e.raw_realm);
    v
}

/// The account files, sorted by relative path: (relative path with `/`, full path).
fn find_files(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    let Some(wtf) = lookup_ci(root, "WTF".as_ref()) else {
        return found;
    };
    let wtf_dir = root.join(&wtf);
    let Some(account) = lookup_ci(&wtf_dir, "Account".as_ref()) else {
        return found;
    };
    let account_dir = wtf_dir.join(&account);
    let Ok(rd) = fs::read_dir(&account_dir) else {
        return found;
    };
    for name in rd.filter_map(|e| e.ok()).map(|e| e.file_name()) {
        let acct_dir = account_dir.join(&name);
        let Some(sv) = lookup_ci(&acct_dir, "SavedVariables".as_ref()) else {
            continue;
        };
        let sv_dir = acct_dir.join(&sv);
        let Some(file) = lookup_ci(&sv_dir, "ForeverFriends.lua".as_ref()) else {
            continue;
        };
        let rel = [&wtf, &account, &name, &sv, &file]
            .iter()
            .map(|c| c.to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("/");
        found.push((rel, sv_dir.join(&file)));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    found
}

fn fingerprint(md: &fs::Metadata) -> String {
    let nanos: i128 = match md.modified().map(|t| t.duration_since(UNIX_EPOCH)) {
        Ok(Ok(d)) => i128::try_from(d.as_nanos()).unwrap_or(i128::MAX),
        Ok(Err(e)) => -i128::try_from(e.duration().as_nanos()).unwrap_or(i128::MAX),
        Err(_) => 0,
    };
    format!("{}-{}", md.len(), nanos)
}

type Entries = BTreeMap<Vec<u8>, Entry>;
/// One file's characters, and its addon list when it has one.
type Contents = (Entries, Option<Vec<Addon>>);

/// Reads one file through one handle: the size, the modification time and the bytes all come
/// from the file that was opened, so a file replaced while it is read gives the old content
/// with the old fingerprint, consistently. `after_open` runs between opening and reading (a test
/// hook).
fn read_one(path: &Path, after_open: &dyn Fn()) -> (Result<Contents, Problem>, String) {
    let io_problem = |e: io::Error| Problem::Io(e.kind());
    let mut f = match fs::File::open(path) {
        Ok(f) => f,
        Err(e) => return (Err(io_problem(e)), String::new()),
    };
    let md = match f.metadata() {
        Ok(md) => md,
        Err(e) => return (Err(io_problem(e)), String::new()),
    };
    let fp = fingerprint(&md);
    if md.len() > MAX_FILE_BYTES {
        return (Err(Problem::TooLarge), fp);
    }
    after_open();
    let mut buf = Vec::new();
    if let Err(e) = (&mut f).take(MAX_FILE_BYTES + 1).read_to_end(&mut buf) {
        return (Err(io_problem(e)), fp);
    }
    if buf.len() as u64 > MAX_FILE_BYTES {
        return (Err(Problem::TooLarge), fp);
    }
    let result = parse(&buf)
        .map_err(Problem::Syntax)
        .and_then(|top| Ok((characters(&top)?, addon_list(&top))));
    (result, fp)
}

/// An integer the file may carry: integral, 0 to 2^31. `-0` counts as 0.
fn as_int(v: &Value) -> Option<i64> {
    match v {
        Value::Num(f) if f.fract() == 0.0 && *f >= 0.0 && *f <= 2_147_483_648.0 => Some(*f as i64),
        _ => None,
    }
}

fn as_bytes(v: &Value) -> Option<&[u8]> {
    match v {
        Value::Str(s) => Some(s),
        _ => None,
    }
}

/// What `encoding/json` does to a string that is not UTF-8: each bad byte becomes U+FFFD, one
/// for one. `String::from_utf8_lossy` differs on truncated sequences, so this goes byte by byte.
pub(crate) fn go_lossy(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    let mut rest = b;
    loop {
        match std::str::from_utf8(rest) {
            Ok(s) => {
                out.push_str(s);
                return out;
            }
            Err(e) => {
                let (good, bad) = rest.split_at(e.valid_up_to());
                out.push_str(&String::from_utf8_lossy(good));
                out.push('\u{FFFD}');
                rest = &bad[1..];
            }
        }
    }
}

/// Pulls the entries of `ForeverFriendsDB`. Entries that lack name, realm or class, or whose
/// name, realm or class is over the limit, are left out; skills keep only id, rank and max. A
/// key that repeats within the file is overwritten by the later entry whatever its `seen`.
fn characters(top: &BTreeMap<String, Value>) -> Result<Entries, Problem> {
    let Some(Value::Table(db)) = top.get("ForeverFriendsDB") else {
        return Err(Problem::NoDb);
    };
    if as_int(db.get("version")) != Some(FORMAT_VERSION) {
        return Err(Problem::UnknownVersion);
    }
    let mut out = Entries::new();
    let Value::Table(chars) = db.get("characters") else {
        return Ok(out);
    };
    for (k, v) in chars.keys.iter().zip(&chars.vals) {
        let (Value::Str(key), Value::Table(t)) = (k, v) else {
            continue;
        };
        let text = |name: &str| as_bytes(t.get(name)).unwrap_or(&[]);
        let (name, realm, class) = (text("name"), text("realm"), text("class"));
        if [name, realm, class]
            .iter()
            .any(|s| s.is_empty() || s.len() > MAX_FIELD_BYTES)
        {
            continue;
        }
        let race = as_bytes(t.get("race"))
            .filter(|r| r.len() <= MAX_FIELD_BYTES)
            .unwrap_or(&[]);
        let ch = Character {
            name: go_lossy(name),
            realm: go_lossy(realm),
            class: go_lossy(class),
            race: go_lossy(race),
            race_id: as_int(t.get("race_id")).unwrap_or(0),
            level: as_int(t.get("level")).unwrap_or(0),
            seen: as_int(t.get("seen")).unwrap_or(0),
            skills: match t.get("skills") {
                Value::Table(sk) => skills(sk),
                _ => Vec::new(),
            },
        };
        out.insert(
            key.clone(),
            Entry {
                key: key.clone(),
                raw_name: name.to_vec(),
                raw_realm: realm.to_vec(),
                ch,
            },
        );
    }
    Ok(out)
}

/// `ForeverFriendsDB.addons.list` as it is sent, `None` when the file has none. An entry that is
/// not a table, or has no name to send, is skipped.
fn addon_list(top: &BTreeMap<String, Value>) -> Option<Vec<Addon>> {
    let Some(Value::Table(db)) = top.get("ForeverFriendsDB") else {
        return None;
    };
    let Value::Table(addons) = db.get("addons") else {
        return None;
    };
    let Value::Table(list) = addons.get("list") else {
        return None;
    };
    let entry = |v: &Value| {
        let Value::Table(t) = v else { return None };
        let text = |name: &str| go_lossy(as_bytes(t.get(name)).unwrap_or(&[]));
        let off = *t.get("off") == Value::Bool(true);
        addons::entry(&text("folder"), &text("title"), &text("version"), off)
    };
    Some(list.list().into_iter().filter_map(entry).take(MAX_ADDONS).collect())
}

fn skills(sk: &Table) -> Vec<Skill> {
    let mut out = Vec::new();
    for s in sk.list() {
        let Value::Table(st) = s else { continue };
        if out.len() >= MAX_SKILLS {
            continue;
        }
        let Some(id) = as_int(st.get("id")) else { continue };
        out.push(Skill {
            id,
            rank: as_int(st.get("rank")).unwrap_or(0),
            max: as_int(st.get("max")).unwrap_or(0),
        });
    }
    out
}

#[cfg(test)]
#[path = "read_tests.rs"]
mod tests;
