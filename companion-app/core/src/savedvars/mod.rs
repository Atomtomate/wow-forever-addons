//! Reads the file the game client writes for the addon (`docs/CONTRACT.md` §1).
//!
//! The file is Lua, but only the dialect the client emits; nothing is executed. [`parse`] reads
//! the dialect into [`Value`]s.

mod parse;
#[cfg(test)]
mod parse_tests;

pub use parse::{ParseError, Table, Value, parse};
