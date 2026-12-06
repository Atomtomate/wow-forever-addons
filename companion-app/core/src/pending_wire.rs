//! Temporary copies of the wire types of `docs/CONTRACT.md` §3, until piece 2 lands its `wire`
//! module.
//!
//! Every item here copies the Go package `companion/internal/wire` field for field (same names in
//! snake_case, same limits, no serde), so that replacing this module is a change of `use` lines
//! and nothing else. Each item is "temporary: replaced by piece 2's `wire`". The module is
//! public only because [`crate::savedvars::Snapshot`] and [`crate::dataaddon::write`] carry these
//! types in their signatures.

/// Temporary: replaced by piece 2's `wire`. Most characters one upload carries.
pub const MAX_CHARACTERS: usize = 50;
/// Temporary: replaced by piece 2's `wire`. Most skill lines one character carries.
pub const MAX_SKILLS: usize = 40;
/// Temporary: replaced by piece 2's `wire`. Longest name, realm, class or race, in bytes.
pub const MAX_FIELD_BYTES: usize = 64;

/// Temporary: replaced by piece 2's `wire`. One skill line as sent: the localized name stays on
/// the PC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    /// The game's skill line id.
    pub id: i64,
    /// Current rank.
    pub rank: i64,
    /// Highest rank for now.
    pub max: i64,
}

/// Temporary: replaced by piece 2's `wire`. One entry of the upload.
///
/// Text holds what the JSON encoder of the Go program would have sent: bytes that are not UTF-8
/// became U+FFFD one by one (see `savedvars::go_lossy`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Character {
    /// Character name, 1 to [`MAX_FIELD_BYTES`] bytes.
    pub name: String,
    /// Realm name, 1 to [`MAX_FIELD_BYTES`] bytes.
    pub realm: String,
    /// Class token, 1 to [`MAX_FIELD_BYTES`] bytes.
    pub class: String,
    /// Race, empty when the file gave none (or one that was too long).
    pub race: String,
    /// Level, 0 when unknown.
    pub level: i64,
    /// Skill lines, at most [`MAX_SKILLS`]; empty when the entry had no usable line.
    pub skills: Vec<Skill>,
    /// The game's time of the last read that named this character.
    pub seen: i64,
}

/// Temporary: replaced by piece 2's `wire`. A character in the member list the hub sends back.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RosterChar {
    /// Character name.
    pub name: String,
    /// Class name as the hub displays it.
    pub class: String,
    /// Level, 0 when unknown (not written then).
    pub level: i64,
    /// Whether this is the member's main.
    pub main: bool,
}

/// Temporary: replaced by piece 2's `wire`. One member of the hub's list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RosterMember {
    /// Display name.
    pub name: String,
    /// The member's characters.
    pub characters: Vec<RosterChar>,
}

/// Temporary: replaced by piece 2's `wire`. The hub's member list.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Roster {
    /// Members in the hub's order.
    pub members: Vec<RosterMember>,
}
