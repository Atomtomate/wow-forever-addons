//! What the window shows, made from what the hub said. No Tauri here, so it is tested alone.

use forever_friends_core::link::LinkError;
use forever_friends_core::service::{SetUpError, Stopped};
use forever_friends_core::wire::{InGame, Roster};
use serde::Serialize;

/// One friend. In game, `character` is the hub's most recently recorded one; otherwise it is
/// their main.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row {
    pub name: String,
    pub in_game: bool,
    pub character: Option<String>,
}

/// What the setup form starts with.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Form {
    pub hub: String,
    pub game: String,
    /// The site has linked this PC and only the game folder is missing: the page asks for that alone.
    pub linked: bool,
}

/// The page's whole state. `state` is one of `starting`, `list`, `not_set_up` (with a `form`),
/// `linking` (with the `code` and its `url` once the site has given them) and `elsewhere`;
/// `count` is `None` when the hub does not say who is in game; `note` is what went wrong.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct View {
    pub state: &'static str,
    pub count: Option<usize>,
    pub rows: Vec<Row>,
    pub note: Option<String>,
    pub form: Option<Form>,
    pub code: Option<String>,
    pub url: Option<String>,
}

impl View {
    pub fn of(state: &'static str) -> Self {
        Self {
            state,
            ..Self::default()
        }
    }

    pub fn form(note: Option<String>, form: Form) -> Self {
        Self {
            note,
            form: Some(form),
            ..Self::of("not_set_up")
        }
    }

    /// The one line for the tray: who is in game, or "Forever Friends" when that is not known.
    pub fn line(&self) -> String {
        match (self.state, self.count) {
            ("list", Some(0)) => "Nobody in game".into(),
            ("list", Some(n)) => format!("{n} in game"),
            ("not_set_up", _) => "Not set up".into(),
            ("linking", _) => "Setting up".into(),
            _ => "Forever Friends".into(),
        }
    }
}

const UNLINKED: &str = "This PC is no longer linked to the site. Connect it again.";

/// What the window shows once the loop stopped, and how many seconds until it looks again: the
/// state, a note for the form, the wait. `None` when it was only told to start over.
pub fn after(stopped: &Stopped) -> Option<(&'static str, Option<String>, u64)> {
    Some(match stopped {
        Stopped::Cancelled => return None,
        Stopped::AlreadyRunning => ("elsewhere", None, 60),
        Stopped::Unlinked | Stopped::Removed => ("not_set_up", Some(UNLINKED.into()), 5),
        Stopped::Unusable(why) => ("not_set_up", Some(why.clone()), 5),
        Stopped::NotLinked => ("not_set_up", None, 5),
    })
}

/// A setup failure in plain words, with what to do next.
pub fn plain(e: &SetUpError) -> String {
    match e {
        SetUpError::Game => format!("{e} Pick the folder named _forever_ inside World of Warcraft."),
        SetUpError::Address(why) => {
            format!("The site address does not look right ({why}). Copy it from the site's Companion page.")
        }
        SetUpError::Expired => "The code expired or was declined. Press Connect for a new one.".into(),
        SetUpError::Link(LinkError::Busy) => "Too many tries from this network; try again in a few minutes.".into(),
        SetUpError::Link(LinkError::Unreachable(why)) => format!(
            "Could not reach the site ({why}). Check the address and the internet connection, then press Connect again."
        ),
        SetUpError::Link(LinkError::Rejected(why)) => {
            format!("The site refused this PC ({why}). Check the address and try again.")
        }
        e => format!("{e} Press Connect to try again."),
    }
}

/// Everyone in the hub's order, those in game first; an `in_game` entry for someone not in the
/// roster is dropped.
pub fn rows(roster: &Roster, in_game: Option<&[InGame]>) -> View {
    let (mut here, mut away) = (Vec::new(), Vec::new());
    for m in &roster.members {
        let live = in_game.and_then(|g| g.iter().find(|i| i.member == m.name));
        match live {
            Some(i) => here.push(Row {
                name: m.name.clone(),
                in_game: true,
                character: i.character.clone(),
            }),
            None => away.push(Row {
                name: m.name.clone(),
                in_game: false,
                character: m.characters.iter().find(|c| c.main).map(|c| c.name.clone()),
            }),
        }
    }
    let count = in_game.map(|_| here.len());
    here.append(&mut away);
    View {
        count,
        rows: here,
        ..View::of("list")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use forever_friends_core::wire::{RosterChar, RosterMember};

    fn member(name: &str, main: Option<&str>) -> RosterMember {
        RosterMember {
            name: name.into(),
            characters: main
                .map(|c| RosterChar {
                    name: c.into(),
                    main: true,
                    ..RosterChar::default()
                })
                .into_iter()
                .collect(),
        }
    }

    fn live(member: &str, character: Option<&str>) -> InGame {
        InGame {
            member: member.into(),
            character: character.map(Into::into),
        }
    }

    #[test]
    fn those_in_game_come_first_then_everyone_else_with_their_main() {
        let roster = Roster {
            members: vec![
                member("Anna", Some("Thrallina")),
                member("Bo", Some("Bolt")),
                member("Cy", None),
            ],
        };
        let v = rows(
            &roster,
            Some(&[live("Cy", None), live("Anna", Some("Alt")), live("Nobody", Some("X"))]),
        );
        let got: Vec<_> = v
            .rows
            .iter()
            .map(|r| (r.name.as_str(), r.in_game, r.character.as_deref()))
            .collect();
        assert_eq!(
            got,
            [
                ("Anna", true, Some("Alt")),
                ("Cy", true, None),
                ("Bo", false, Some("Bolt"))
            ]
        );
        assert_eq!((v.state, v.count), ("list", Some(2)));
        assert_eq!(v.line(), "2 in game");
    }

    #[test]
    fn what_stopped_decides_the_window_and_the_wait() {
        assert_eq!(after(&Stopped::Cancelled), None);
        assert_eq!(after(&Stopped::AlreadyRunning), Some(("elsewhere", None, 60)));
        assert_eq!(after(&Stopped::NotLinked), Some(("not_set_up", None, 5)));
        let gone = after(&Stopped::Removed).expect("shown");
        assert!(gone.1.expect("note").contains("no longer linked"));
        assert_eq!(
            after(&Stopped::Unusable("key".into())).and_then(|a| a.1).as_deref(),
            Some("key")
        );
        let said = plain(&SetUpError::Link(LinkError::Unreachable("timeout".into())));
        assert!(said.contains("timeout") && said.ends_with("press Connect again."));
    }

    #[test]
    fn an_older_hub_gives_one_list_and_no_count() {
        let roster = Roster {
            members: vec![member("Anna", Some("Thrallina"))],
        };
        let v = rows(&roster, None);
        assert_eq!((v.count, v.rows[0].in_game), (None, false));
        assert_eq!(v.line(), "Forever Friends");
        assert_eq!(rows(&roster, Some(&[])).line(), "Nobody in game");
    }
}
