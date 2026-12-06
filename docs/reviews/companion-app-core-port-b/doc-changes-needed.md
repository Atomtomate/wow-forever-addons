# Doc changes this pull request needs from the owner's session

The implementing agent may not edit `CLAUDE.md`, `.claude/agents.local.md`,
`docs/DECISIONS.md`, `docs/HANDOFF.md`, `docs/IDEAS.md` or `docs/RESEARCH.md`. These are the
edits those files need after this pull request (core port B). Already made in this pull
request: the `docs/CONTRACT.md` section 5 sentence (first commit, reworded in the fold), and
`companion-app/README.md`.

## 1. The Deck is the first user (`docs/HANDOFF.md`, `docs/IDEAS.md`, `docs/DECISIONS.md`)

Per the coordinator, the owner wants "a first iteration on their father's Steam Deck"
(2026-12-06). The owner's own words on how he plays: "he launches wow through steam -> launch
battle.net then he clicks on play". So the game is started by Battle.net inside the Proton
prefix that Steam made for the Battle.net shortcut. Consequences the code already follows:

- The Battle.net launcher and its Agent run before, during and after the game, so the process
  rules never match `Battle.net.exe`, `Agent.exe` or their helpers (fixtures in
  `core/src/gamefind.rs`).
- The game is a Wine process: its `exe` is the loader, not a file in the game folder.
- The game folder sits inside `compatdata/<id>/pfx/drive_c/...`; the member still picks it. The
  core never searches `compatdata`; whether the setup may suggest a folder is open.

**Question for the owner:** does a Linux/Deck build come before the Windows release (piece 5)?
The plan orders Windows first; "first user" says otherwise. Do not file the Deck under piece 6
until this is answered.

**`docs/DECISIONS.md:104-107` no longer holds** as written: it says finding the game under
Wine/Proton is "the work right after version one" and that until then a Linux player "does not
show as in game". The rules now exist (fixture-tested, waiting for the Deck run), and the Deck
is the first user, not a later platform.

## 2. `docs/HANDOFF.md`

- **Piece 3** (core port B): done in this pull request except that **the syncer is not ported**
  (session decision D-b; the sync loop needs piece 2's wire and client). Move it to piece 4 or
  name it as the remainder of piece 3. `pending_wire` and `pending_atomic` are temporary;
  piece 2's `wire` and `atomic_file` replace them, and the stand-ins match their names and
  signatures where the behaviour is identical (`RosterChar.level` is `u16`,
  `write(path, data, dir_mode, file_mode)`), so the swap is a `use` change.
- **Piece 6** (macOS and Linux): its first user is the Deck, see section 1 and its order. Its
  to-do starts from "Verify on a Steam Deck" in `companion-app/README.md`.
- The golden vectors are the contract between Go and Rust (section 6).

## 3. `docs/IDEAS.md`

The "Companion on macOS and Linux" entry says Proton matching "is the likely way; nobody has
tried it". Update: the rule is written (path, then a name fallback, both only for Wine loaders or
name matches), tested on fixtures, and waits for the Deck run; and the first user is a Deck
player (section 1).

## 4. `docs/RESEARCH.md` section 7.5, item 10

"Game detection under Wine or Proton and on macOS: as open as `companion/README.md` says."
Replace with: under Wine/Proton the rules exist and are fixture-tested; **not verified**: the
Forever client's executable name under Proton (the guess `Wow.exe`), the loader names, what
`/proc/<pid>/cmdline` starts with, whether paths start with `/run/host`, and the folder casing
on disk. macOS still has no process source (`NoProcesses`). All are answered by "Verify on a
Steam Deck" in `companion-app/README.md`; add the dated result there.

## 5. `.claude/agents.local.md:84-86` and `docs/DECISIONS.md:104-107` (old section 5 wording)

`.claude/agents.local.md:84-86` restates `docs/CONTRACT.md` section 5 as "writes only inside the
two ForeverFriends addon folders ... nothing else" and "looks at nothing inside" programs. The
new section 5 sentence says what it reads of a running program on Linux (executable path and
short name; for a Wine or Proton loader or a name match, the first command-line argument and the
working folder; nothing stored, logged or sent) and that it may create `Interface/AddOns`. Point
the file at section 5 rather than restating it. Also name the two rules the architecture review
found missing in its Rust layer rules (lines 39-42): seam traits are `Send + Sync`, and
operating-system facts come only from `platform`.

## 6. The vectors are frozen when `companion/` goes (`docs/HANDOFF.md` piece 5)

`companion-app/core/tests/golden-coreb/` (a sibling of piece 2's `golden/`, which its generator
owns whole) is written by `companion/cmd/golden-coreb` and checked for staleness by a Go test.
Once piece 5 removes `companion/` the generator and that test go too and the vectors stay as
**frozen fixtures**: a change to them is then a change of format and goes through
`docs/CONTRACT.md` first. Piece 5 deletes the `golden-coreb` Makefile target and keeps the
folder's `.gitattributes` and the root `.gitattributes` lines for the vectors and for
`addons/ForeverFriends/*.toc` and `*.lua`.

## 7. `companion-app/README.md` line 25, "Windows first"

"macOS and Linux installers. Windows first." is no longer the whole story (section 1); suggested
once the owner answers the question there: "Windows and the Steam Deck first, in the order the
owner decides." Left unchanged here for the owner to word.

## 8. For the owner when reviewing

- The core crate compiles `addons/ForeverFriends/*.toc` and `*.lua` into the library. A rename or
  removal of `ForeverFriends.toc` fails the build with "the ForeverFriends addon cannot be
  embedded: ... has no ForeverFriends.toc". `companion-app.yml` also runs on changes to them.
- One CI job, `check`, runs fmt, clippy and tests on Linux, Windows and macOS. The first run on
  the two other systems failed on casing (reviews in this folder); the fold fixed the
  case-insensitive lookup, which now returns the directory entry's own name.
- Merge friction with piece 2 (`pr-architecture-review.md` finding 6): `.gitattributes`,
  `Makefile` `.PHONY`, `companion-app.yml`, and one CI job overlap with piece 2's `core` job.
