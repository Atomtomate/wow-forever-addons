//! The JSON shapes and numeric limits of `docs/CONTRACT.md` §3, so that the code which sends, the
//! code which reads the game's file and the code which writes the data addon cannot disagree about
//! them.
//!
//! Bodies are written by [`to_body`], which reproduces Go's `json.Marshal` byte for byte: field
//! order as declared here, every `omitempty` field left out when it is zero, empty or absent, and
//! `<`, `>`, `&`, U+2028 and U+2029 escaped as `<` and so on. The member list the hub sends
//! back is read by [`parse_roster`], which skips an entry outside the bounds and keeps the rest.
#![deny(missing_docs, clippy::unwrap_used, clippy::expect_used)]

use crate::jsonio::{self, Node};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Protocol version in every body.
pub const VERSION: i64 = 1;
/// Most characters in one upload.
pub const MAX_CHARACTERS: usize = 50;
/// Most skill lines per character.
pub const MAX_SKILLS: usize = 40;
/// Longest text field the hub keeps, in bytes.
pub const MAX_FIELD_BYTES: usize = 64;
/// Most addons in one upload.
pub const MAX_ADDONS: usize = 200;
/// Longest addon name sent, in bytes.
pub const MAX_ADDON_NAME: usize = 64;
/// Longest addon version sent, in bytes.
pub const MAX_ADDON_VERSION: usize = 32;
/// Largest request body the hub accepts.
pub const MAX_BODY_BYTES: usize = 128 << 10;
/// Longest member display name in the member list, in bytes.
pub const MAX_MEMBER_NAME: usize = 160;
/// Most characters kept per member of the member list.
pub const MAX_MEMBER_CHARS: usize = 60;
/// Length of a PC's name the hub keeps, in characters (Unicode code points).
pub const MAX_DEVICE_NAME: usize = 40;
/// Bound on what the companion reads of any answer; a member list for fifteen people is a few KiB,
/// so this only stops a runaway server.
pub const MAX_ANSWER_BYTES: usize = 4 << 20;

/// Why a body could not be written or the member list not read.
#[derive(Debug, thiserror::Error)]
pub enum WireError {
    /// The member list is not an object with a `members` array.
    #[error("member list has the wrong shape")]
    RosterShape,
    /// A value could not be turned into JSON.
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

fn is_zero<T: Default + PartialEq>(v: &T) -> bool {
    *v == T::default()
}

/// One skill line as sent: the localized name stays on the PC.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Skill {
    /// The skill's id.
    pub id: i64,
    /// Current rank.
    pub rank: i64,
    /// Highest rank.
    pub max: i64,
}

/// One entry of the upload. `skills` is empty, and so left out of the body, unless the addon's
/// entry has at least one usable line. When the hub replaces a character's professions:
/// `docs/CONTRACT.md` §4.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Character {
    /// Character name.
    pub name: String,
    /// Realm name.
    pub realm: String,
    /// Class token.
    pub class: String,
    /// Race, left out when empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub race: String,
    /// The race's id, which tells apart two races with one token; left out when 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub race_id: i64,
    /// Level, left out when 0.
    #[serde(skip_serializing_if = "is_zero")]
    pub level: i64,
    /// Skill lines, left out when there are none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub skills: Vec<Skill>,
    /// Unix time the addon last saw the character.
    pub seen: i64,
}

/// One addon as sent (§3.5). The folder's name stays on the PC, except as the name of an addon
/// without a title.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Addon {
    /// The title without the client's codes.
    pub name: String,
    /// Version, left out when empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub version: String,
    /// Switched off for every character of the account; left out when not.
    #[serde(skip_serializing_if = "is_zero")]
    pub off: bool,
}

/// The `addons` object of the sync body.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AddonList {
    /// In the client's order.
    pub list: Vec<Addon>,
}

/// A stretch of failed requests, in the companion's clock, UTC.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outage {
    /// First failure, `2006-01-02T15:04:05Z`.
    pub from: String,
    /// Last failure.
    pub to: String,
}

/// The body of `POST /api/companion/sync`. Field order is the order of the contract's test vector.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SyncRequest {
    /// Protocol version, [`VERSION`].
    pub v: i64,
    /// Whether the game was running.
    pub game_running: bool,
    /// The characters, left out when empty.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub characters: Vec<Character>,
    /// The PC's addon list, sent only beside characters; an empty list empties the hub's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub addons: Option<AddonList>,
    /// An outage to report, left out when none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub outage: Option<Outage>,
    /// The member-list version the companion holds, left out when empty.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub roster_etag: String,
}

/// The body of `link/status` and `unlink`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct VersionOnly {
    /// Protocol version.
    pub v: i64,
}

/// The body of the unsigned `POST /api/companion/link`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LinkRequest {
    /// Protocol version.
    pub v: i64,
    /// The PC's name.
    pub device_name: String,
    /// The device's public key, standard base64 with padding.
    pub public_key: String,
    /// The one-time code of `docs/CONTRACT.md` §3.4, left out when empty (a link by hand has none).
    #[serde(skip_serializing_if = "String::is_empty")]
    pub connect_code: String,
}

/// What the hub answers to [`LinkRequest`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkResponse {
    /// The device id the hub made.
    pub device: String,
    /// The code the member types on the site.
    pub user_code: String,
    /// Seconds until the hub forgets the link.
    pub expires_in: i64,
    /// Seconds between two asks.
    pub interval: i64,
}

/// What the hub answers to `link/status`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusResponse {
    /// Whether the member approved this device.
    pub linked: bool,
    /// The member's name once linked.
    pub member: String,
}

/// A character in the member list the hub sends back.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RosterChar {
    /// Name.
    pub name: String,
    /// Class.
    pub class: String,
    /// Level, 0 when the hub sent none in 1..=999.
    pub level: u16,
    /// Whether it is the member's main.
    pub main: bool,
}

/// One member of the hub's list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RosterMember {
    /// Display name.
    pub name: String,
    /// Their characters.
    pub characters: Vec<RosterChar>,
}

/// The hub's member list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Roster {
    /// The members that passed the bounds.
    pub members: Vec<RosterMember>,
}

/// One member the hub says is in game; `character` is the most recently recorded one, not
/// necessarily the one played now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InGame {
    /// A roster member's name.
    pub member: String,
    /// Their most recently recorded character, when the hub knows one.
    pub character: Option<String>,
}

/// The part of the 200 answer of sync the companion uses, with the member list already checked by
/// [`parse_roster`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SyncResponse {
    /// Who is in game; `None` when the hub did not say (an older hub, or a wrong shape).
    pub in_game: Option<Vec<InGame>>,
    /// The version of the member list.
    pub roster_etag: String,
    /// The member list, when the hub sent one.
    pub roster: Option<Roster>,
}

/// The byte string `docs/CONTRACT.md` §3.2 signs. Here, in a module with no client code, so that
/// [`crate::hub`] and the fake hub build it from one definition; `hub/signing.json` pins it.
pub fn signing_string(method: &str, path: &str, device: &str, seq: u64, body: &[u8]) -> Vec<u8> {
    format!("FF1\n{method}\n{path}\n{device}\n{seq}\n{:x}", Sha256::digest(body)).into_bytes()
}

/// Write `v` as the exact bytes Go's `json.Marshal` would.
pub fn to_body<T: Serialize>(v: &T) -> Result<Vec<u8>, WireError> {
    Ok(jsonio::to_vec_compact(v)?)
}

/// Read the member list the hub sent. It skips an entry outside the contract's bounds and keeps
/// the rest, because one long display name on the hub must not turn every sync into an outage; it
/// fails only when the shape is wrong. Name limits count bytes, as `docs/CONTRACT.md` §3 does.
pub fn parse_roster(raw: &[u8]) -> Result<Roster, WireError> {
    let node = jsonio::parse(raw).map_err(|_| WireError::RosterShape)?;
    parse_roster_node(&node)
}

/// [`parse_roster`] on a value that is already parsed.
pub(crate) fn parse_roster_node(node: &Node) -> Result<Roster, WireError> {
    let top = jsonio::object(node).map_err(|_| WireError::RosterShape)?;
    // `members` is a pointer to a slice: a later null resets it (the list is then missing), but a
    // value of the wrong type anywhere under the name is an error even when a later one is right.
    if jsonio::occurrences(top, "members").any(|n| !matches!(n, Node::Null | Node::Array(_))) {
        return Err(WireError::RosterShape);
    }
    let Some(Node::Array(members)) = jsonio::last_field(top, "members") else {
        return Err(WireError::RosterShape);
    };
    Ok(Roster {
        members: members.iter().filter_map(read_member).collect(),
    })
}

/// Read `in_game` (`docs/CONTRACT.md` §3.3): a wrong shape is `None`, an entry out of bounds is
/// skipped, and a `character` of the wrong type is left out.
pub(crate) fn parse_in_game(node: &Node) -> Option<Vec<InGame>> {
    let Node::Array(items) = node else { return None };
    Some(
        items
            .iter()
            .filter_map(|n| {
                let Node::Object(e) = n else { return None };
                let member = jsonio::str_field(e, "member").ok()??;
                let character = jsonio::str_field(e, "character")
                    .ok()
                    .flatten()
                    .filter(|c| !c.is_empty() && c.len() <= MAX_FIELD_BYTES);
                (!member.is_empty() && member.len() <= MAX_MEMBER_NAME).then(|| InGame {
                    member: member.to_owned(),
                    character: character.map(str::to_owned),
                })
            })
            .collect(),
    )
}

fn read_member(m: &Node) -> Option<RosterMember> {
    let e = match m {
        Node::Object(e) => e,
        _ => return None,
    };
    let name = jsonio::str_field(e, "name").ok()?.unwrap_or("");
    // `characters` is a slice: a later null resets it, a later array replaces it.
    for n in jsonio::occurrences(e, "characters") {
        if !matches!(n, Node::Null | Node::Array(_)) {
            return None;
        }
    }
    if name.is_empty() || name.len() > MAX_MEMBER_NAME {
        return None;
    }
    let chars: &[Node] = match jsonio::last_field(e, "characters") {
        Some(Node::Array(a)) => a,
        _ => &[],
    };
    let mut characters = Vec::new();
    for c in chars {
        if characters.len() >= MAX_MEMBER_CHARS {
            break;
        }
        if let Some(ch) = read_char(c) {
            characters.push(ch);
        }
    }
    Some(RosterMember {
        name: name.to_owned(),
        characters,
    })
}

fn read_char(c: &Node) -> Option<RosterChar> {
    let Node::Object(e) = c else { return None };
    let name = jsonio::str_field(e, "name").ok()?.unwrap_or("");
    let class = jsonio::str_field(e, "class").ok()?.unwrap_or("");
    let level = jsonio::number_field(e, "level").ok()?.flatten();
    let main = jsonio::bool_field(e, "main").ok()?.unwrap_or(false);
    if name.is_empty() || name.len() > MAX_FIELD_BYTES || class.len() > MAX_FIELD_BYTES {
        return None;
    }
    Some(RosterChar {
        name: name.to_owned(),
        class: class.to_owned(),
        level: level
            .filter(|n| (1..=999).contains(n))
            .and_then(|n| u16::try_from(n).ok())
            .unwrap_or(0),
        main,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_worst_case_under_128_kib() {
        let s = "x".repeat(MAX_FIELD_BYTES);
        let skills = vec![
            Skill {
                id: 999_999,
                rank: 300,
                max: 300
            };
            MAX_SKILLS
        ];
        let c = Character {
            name: s.clone(),
            realm: s.clone(),
            class: s.clone(),
            race: s,
            race_id: 1 << 31,
            level: 60,
            skills,
            seen: 1_763_000_000,
        };
        let req = SyncRequest {
            v: 1,
            characters: vec![c; MAX_CHARACTERS],
            ..SyncRequest::default()
        };
        let b = to_body(&req).expect("serialises");
        assert!(b.len() < MAX_BODY_BYTES, "{} bytes", b.len());
    }

    #[test]
    fn request_body_matches_vector() {
        let b = to_body(&SyncRequest {
            v: 1,
            ..SyncRequest::default()
        })
        .expect("serialises");
        assert_eq!(String::from_utf8(b).expect("utf8"), r#"{"v":1,"game_running":false}"#);
    }

    /// The example of `docs/CONTRACT.md` §3.5: an empty version and `off` when on are left out.
    #[test]
    fn the_addon_list_is_written_as_the_contract_shows_it() {
        let addon = |name: &str, version: &str, off| Addon {
            name: name.into(),
            version: version.into(),
            off,
        };
        let list = vec![
            addon("Auctionator", "312", false),
            addon("Questie", "11.2.1", true),
            addon("Bare", "", false),
        ];
        let req = SyncRequest {
            v: 1,
            addons: Some(AddonList { list }),
            ..SyncRequest::default()
        };
        let body = to_body(&req).expect("serialises");
        assert_eq!(
            String::from_utf8(body).expect("utf8"),
            r#"{"v":1,"game_running":false,"addons":{"list":[{"name":"Auctionator","version":"312"},{"name":"Questie","version":"11.2.1","off":true},{"name":"Bare"}]}}"#
        );
    }

    #[test]
    fn in_game_is_read_leniently() {
        let read = |raw: &str| parse_in_game(&jsonio::parse(raw.as_bytes()).expect("json"));
        let g = |m: &str, c: Option<&str>| InGame {
            member: m.into(),
            character: c.map(Into::into),
        };
        assert_eq!(read("[]"), Some(vec![]));
        assert_eq!(read("5"), None);
        assert_eq!(read("null"), None);
        let long = "a".repeat(MAX_MEMBER_NAME + 1);
        let long_char = "c".repeat(MAX_FIELD_BYTES + 1);
        let raw = format!(
            r#"[{{"member":"A","character":"T"}},{{"member":"B"}},{{"member":"C","character":5}},{{"member":"D","character":"{long_char}"}},{{"member":"{long}"}},{{"member":5}},7]"#
        );
        assert_eq!(
            read(&raw),
            Some(vec![g("A", Some("T")), g("B", None), g("C", None), g("D", None)])
        );
    }

    #[test]
    fn parse_roster_skips_out_of_bounds() {
        let long = "a".repeat(MAX_MEMBER_NAME + 1);
        let chars: Vec<String> = (0..MAX_MEMBER_CHARS + 5)
            .map(|_| r#"{"name":"Cxxx"}"#.to_owned())
            .collect();
        let raw = format!(
            r#"{{"members":[{{"name":"{long}","characters":[]}},{{"name":"Anna","characters":[{{"name":"{}"}},{{"name":"Thrallina","class":"Shaman","level":23,"main":true}},{{"name":"Lvl","level":23.5}}]}},{{"name":"Many","characters":[{}]}},{{"name":5}}]}}"#,
            "b".repeat(65),
            chars.join(",")
        );
        let r = parse_roster(raw.as_bytes()).expect("shape is right");
        assert_eq!(r.members.len(), 2);
        assert_eq!(r.members[0].name, "Anna");
        assert_eq!(r.members[0].characters.len(), 2);
        assert_eq!(r.members[0].characters[1].level, 0);
        assert!(r.members[0].characters[0].main);
        assert_eq!(r.members[1].characters.len(), MAX_MEMBER_CHARS);
    }

    #[test]
    fn parse_roster_wrong_shape() {
        for raw in ["[]", "{}", r#"{"members":{}}"#, r#""x""#, ""] {
            assert!(parse_roster(raw.as_bytes()).is_err(), "{raw:?} accepted");
        }
    }
}
