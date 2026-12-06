//! Reads the file the game client writes for the addon (`docs/CONTRACT.md` §1).
//!
//! The file is Lua, but only the dialect the client emits; nothing is executed. [`parse`] reads
//! the dialect into [`Value`]s, and [`read`] finds every account's `ForeverFriends.lua` below
//! the game folder and merges what they hold into the character list the sync sends.
//!
//! The game folder is polled, not watched: the caller calls [`read`] on a timer and compares
//! each [`File::fingerprint`] with the last one.

mod parse;
#[cfg(test)]
mod parse_tests;
mod read;

pub use parse::{ParseError, Table, Value, parse};
pub use read::{FORMAT_VERSION, File, MAX_FILE_BYTES, Problem, Snapshot, read};
