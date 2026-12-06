//! Puts the ForeverFriends addon, which the companion carries inside itself, into the game's
//! `AddOns` folder (`docs/DECISIONS.md` D7). It never writes outside that folder and leaves a
//! link alone, because a link is how a developer loads a checkout.
//!
//! The addon's files come through [`AddonSource`]: [`embedded::Embedded`] in the app, a map in
//! tests. The caller works out the `AddOns` folder with [`addons_dir`] and says whether paths on
//! this system ignore case (`platform::case_fold_paths`).

pub mod embedded;
mod toc;

use std::ffi::OsStr;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::pathx::{fold, resolve_ci};
use crate::pending_atomic::atomic_write;

pub use toc::{Toc, TocError, compare_versions, parse_toc};

/// The folder, and the `.toc`, this module installs.
pub const ADDON_NAME: &str = "ForeverFriends";

/// Where the addon's files come from: a name relative to the addon folder, to bytes.
pub trait AddonSource {
    /// The bytes of file `name` (forward slashes), or `None` when this build does not carry it.
    fn read(&self, name: &str) -> Option<Vec<u8>>;
}

/// The `Interface/AddOns` folder of the game at `game`, found case-insensitively (see
/// [`crate::pathx::resolve_ci`]): the disk's own spelling where it exists, `Interface` and
/// `AddOns` where it does not. Nothing is created; [`ensure_addons_dir`] creates it.
pub fn addons_dir(game: &Path) -> PathBuf {
    resolve_ci(game, &["Interface", "AddOns"])
}

/// [`addons_dir`], created when it is missing, in the game's casing for what is missing.
///
/// # Errors
/// The file system's error when the folder cannot be created.
pub fn ensure_addons_dir(game: &Path) -> io::Result<PathBuf> {
    let dir = addons_dir(game);
    fs::create_dir_all(&dir)?;
    Ok(dir)
}

/// The `ForeverFriends` folder inside an `AddOns` folder, found case-insensitively.
pub fn addon_dir(addons_dir: &Path) -> PathBuf {
    resolve_ci(addons_dir, &[ADDON_NAME])
}

/// Reads `ForeverFriends.toc` from the addon source.
///
/// # Errors
/// [`InstallError::NoToc`] when the source has none, [`InstallError::Toc`] when it is refused.
pub fn read_toc(src: &dyn AddonSource) -> Result<Toc, InstallError> {
    let b = src.read(&format!("{ADDON_NAME}.toc")).ok_or(InstallError::NoToc)?;
    parse_toc(&b).map_err(InstallError::Toc)
}

/// Whether `p` is a symlink or a Windows junction, or lies behind one. Rust reports a junction
/// as a symlink; the second test catches whatever the file type misses. `fold_case` is the
/// platform's answer to whether paths ignore case.
pub fn is_link(p: &Path, fold_case: bool) -> bool {
    let Ok(md) = fs::symlink_metadata(p) else { return false };
    if md.file_type().is_symlink() {
        return true;
    }
    let parent = p
        .parent()
        .filter(|x| !x.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let (Ok(real_parent), Ok(real), Some(base)) = (fs::canonicalize(parent), fs::canonicalize(p), p.file_name()) else {
        return false;
    };
    let want = real_parent.join(base);
    if fold_case {
        fold(&real.to_string_lossy()) != fold(&want.to_string_lossy())
    } else {
        real != want
    }
}

/// What [`install`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// There was nothing, or an interrupted first install: now it is there.
    Installed,
    /// An older version, or a folder that was not ours and the member agreed: replaced.
    Updated,
    /// The same version with a file changed on disk: put back.
    Repaired,
    /// The same version, every file as shipped.
    Current,
    /// A link, presumably to a checkout.
    LeftLinked,
    /// A newer version is installed.
    LeftNewer,
    /// The folder is not ours and the member chose not to replace it.
    LeftForeign,
}

impl Action {
    /// The sentence the Go program printed for this outcome.
    pub fn as_str(self) -> &'static str {
        match self {
            Action::Installed => "installed",
            Action::Updated => "updated",
            Action::Repaired => "repaired",
            Action::Current => "already current",
            Action::LeftLinked => "left alone: it is a link, presumably to a checkout",
            Action::LeftNewer => "left alone: a newer version is installed",
            Action::LeftForeign => "left alone: the folder is not ours and you chose not to replace it",
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Why [`install`] did nothing or stopped half way.
#[derive(Debug)]
pub enum InstallError {
    /// The addon source has no `ForeverFriends.toc`.
    NoToc,
    /// Its `.toc` was refused.
    Toc(TocError),
    /// The folder holds something else and nobody may be asked.
    Foreign,
    /// The `.toc` lists a file this build does not carry.
    MissingFile(String),
    /// The file system said no.
    Io(io::Error),
}

impl InstallError {
    /// A short stable name for logs and the golden vectors: `toc`, `foreign`, `missing` or `io`.
    pub fn kind(&self) -> &'static str {
        match self {
            InstallError::NoToc | InstallError::Toc(_) => "toc",
            InstallError::Foreign => "foreign",
            InstallError::MissingFile(_) => "missing",
            InstallError::Io(_) => "io",
        }
    }
}

impl fmt::Display for InstallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InstallError::NoToc => write!(f, "the addon carries no {ADDON_NAME}.toc"),
            InstallError::Toc(e) => e.fmt(f),
            InstallError::Foreign => write!(f, "the ForeverFriends folder exists and is not this addon"),
            InstallError::MissingFile(name) => {
                write!(f, "the addon's .toc lists {name}, which this build does not carry")
            }
            InstallError::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for InstallError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            InstallError::Toc(e) => Some(e),
            InstallError::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for InstallError {
    fn from(e: io::Error) -> Self {
        InstallError::Io(e)
    }
}

/// What [`install`] did and which version is in place afterwards.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// What happened.
    pub action: Action,
    /// The version now in the folder; for [`Action::LeftNewer`] the newer one that stays, and
    /// for [`Action::LeftForeign`] the one that was not installed.
    pub version: String,
}

/// The base name of a slash-separated path.
fn base(name: &str) -> &str {
    name.rsplit('/').next().unwrap_or(name)
}

/// Whether every entry of a folder without a `.toc` is a file the embedded `.toc` lists (by
/// base name, as the Go program did), or the temporary file of one: what an interrupted first
/// install leaves behind.
fn only_ours(entries: &[(String, bool)], toc: &Toc) -> bool {
    entries.iter().all(|(name, is_dir)| {
        !is_dir
            && toc.files.iter().any(|f| {
                let b = base(f);
                name == b || *name == format!("{b}.tmp")
            })
    })
}

/// Copies the addon in `src` to `addons_dir/ForeverFriends`. `confirm` is asked before replacing
/// a folder that is not ours; `None` means no.
///
/// The states, in order: a link is left alone; a missing or empty folder is installed; a folder
/// without a `.toc` holding only our files (or their temporary files) is an interrupted first
/// install and is finished; any other folder without a `.toc` is foreign (an error without
/// `confirm`, replaced when `confirm` says yes); otherwise the versions are compared: a newer
/// one on disk stays, an older one is replaced, the same one is repaired if any byte differs.
///
/// # Errors
/// [`InstallError`]. A copy that fails part way leaves the old `.toc` in place (it is written
/// last), so the next run repairs it instead of believing it is current.
pub fn install(
    src: &dyn AddonSource,
    addons_dir: &Path,
    fold_case: bool,
    mut confirm: Option<&mut dyn FnMut(&str) -> bool>,
) -> Result<Report, InstallError> {
    let toc = read_toc(src)?;
    let dest = addon_dir(addons_dir);
    let mut report = Report {
        action: Action::Installed,
        version: toc.version.clone(),
    };
    if is_link(&dest, fold_case) {
        report.action = Action::LeftLinked;
        return Ok(report);
    }
    let mut action = Action::Installed;
    let entries = match fs::read_dir(&dest) {
        Ok(rd) => Some(
            rd.map(|e| {
                let e = e?;
                Ok((e.file_name().to_string_lossy().into_owned(), e.file_type()?.is_dir()))
            })
            .collect::<io::Result<Vec<(String, bool)>>>()?,
        ),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e.into()),
    };
    if let Some(entries) = entries.filter(|e| !e.is_empty()) {
        match fs::read(dest.join(format!("{ADDON_NAME}.toc"))) {
            Err(_) if only_ours(&entries, &toc) => {} // an interrupted first install: finish it
            Err(_) => {
                let Some(ask) = confirm.as_mut() else {
                    return Err(InstallError::Foreign);
                };
                let question = format!(
                    "The folder {} holds something that is not this addon. Replace it?",
                    dest.display()
                );
                if !ask(&question) {
                    report.action = Action::LeftForeign;
                    return Ok(report);
                }
                action = Action::Updated;
            }
            Ok(old) => {
                let old_toc = parse_toc(&old).unwrap_or_default();
                report.version = old_toc.version.clone();
                match compare_versions(&old_toc.version, &toc.version) {
                    std::cmp::Ordering::Greater => {
                        report.action = Action::LeftNewer;
                        return Ok(report);
                    }
                    std::cmp::Ordering::Less => action = Action::Updated,
                    std::cmp::Ordering::Equal => action = Action::Current,
                }
            }
        }
    }
    let changed = copy_files(src, &dest, &toc)?;
    report.version = toc.version;
    report.action = if action == Action::Current && changed {
        Action::Repaired
    } else {
        action
    };
    Ok(report)
}

/// Writes every listed file whose bytes differ, the `.toc` last so that a half-finished copy
/// still shows the old version and is repaired by the next run, then removes the `.lua`, `.toc`
/// and `.xml` files directly in the folder that the new version no longer lists.
///
/// Faithful to the Go program, including this: only the folder's own entries are looked at (a
/// file inside a subfolder is never removed), and an entry is compared by its name against the
/// listed paths.
fn copy_files(src: &dyn AddonSource, dest: &Path, toc: &Toc) -> Result<bool, InstallError> {
    let mut changed = false;
    let toc_name = format!("{ADDON_NAME}.toc");
    let names: Vec<&str> = toc
        .files
        .iter()
        .map(String::as_str)
        .chain([toc_name.as_str()])
        .collect();
    for name in &names {
        let want = src
            .read(name)
            .ok_or_else(|| InstallError::MissingFile((*name).to_string()))?;
        let target = dest.join(name);
        if fs::read(&target).is_ok_and(|have| have == want) {
            continue;
        }
        atomic_write(&target, &want)?;
        changed = true;
    }
    if let Ok(rd) = fs::read_dir(dest) {
        for e in rd.filter_map(|e| e.ok()) {
            let name = e.file_name().to_string_lossy().into_owned();
            // Go's filepath.Ext: from the last dot, even when the name starts with it.
            let ext = name.rfind('.').map(|i| name[i..].to_lowercase()).unwrap_or_default();
            let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
            if is_dir || names.contains(&name.as_str()) || ![".lua", ".toc", ".xml"].contains(&ext.as_str()) {
                continue;
            }
            fs::remove_file(e.path())?;
            changed = true;
        }
    }
    Ok(changed)
}

/// Deletes the named addon folders inside `addons_dir`, except one that is a link. Returns a
/// line for each folder it looked at; a name that is empty, `.`, `..` or has a separator is
/// skipped, and so is a folder that is not there.
pub fn remove(addons_dir: &Path, fold_case: bool, names: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for &n in names {
        if n.is_empty() || n == "." || n == ".." || Path::new(n).file_name() != Some(OsStr::new(n)) {
            continue;
        }
        let p = resolve_ci(addons_dir, &[n]);
        let Ok(md) = fs::symlink_metadata(&p) else { continue };
        if is_link(&p, fold_case) {
            out.push(format!("{n}: left alone, it is a link"));
            continue;
        }
        let done = if md.is_dir() {
            fs::remove_dir_all(&p)
        } else {
            fs::remove_file(&p)
        };
        match done {
            Ok(()) => out.push(format!("{n}: removed")),
            Err(e) => out.push(format!("{n}: could not be removed: {e}")),
        }
    }
    out
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
