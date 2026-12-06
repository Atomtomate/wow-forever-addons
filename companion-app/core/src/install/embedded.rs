//! The ForeverFriends addon as built into this library: every `*.toc` and `*.lua` that
//! `addons/ForeverFriends` held at build time (see `build.rs`).

use super::AddonSource;

include!(concat!(env!("OUT_DIR"), "/addon.rs"));

/// The embedded files as (name, bytes), sorted by name.
pub fn files() -> &'static [(&'static str, &'static [u8])] {
    FILES
}

/// The embedded addon as an [`AddonSource`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Embedded;

impl AddonSource for Embedded {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        FILES.iter().find(|(n, _)| *n == name).map(|(_, b)| b.to_vec())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::install::read_toc;

    /// The addon the library carries must hold every file its own `.toc` lists, or setup would
    /// install an addon the game cannot load.
    #[test]
    fn embedded_addon_holds_every_file_its_toc_lists() {
        let toc = read_toc(&Embedded).unwrap();
        // The data addon's .toc copies this value without checking it.
        assert!(
            !toc.interface.is_empty()
                && toc
                    .interface
                    .split(',')
                    .all(|n| !n.is_empty() && n.bytes().all(|c| c.is_ascii_digit())),
            "the embedded Interface value {:?} is not a number list",
            toc.interface
        );
        assert!(!toc.files.is_empty(), "the embedded .toc lists no files");
        for f in &toc.files {
            assert!(Embedded.read(f).is_some(), "{f} is listed in the .toc and not embedded");
        }
    }

    #[test]
    fn files_are_sorted_and_include_the_toc() {
        let names: Vec<&str> = files().iter().map(|(n, _)| *n).collect();
        let mut sorted = names.clone();
        sorted.sort();
        assert_eq!(names, sorted);
        assert!(names.contains(&"ForeverFriends.toc"));
    }
}
