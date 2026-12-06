# pr-direction-review: PR #9, piece 3 "core port B" (head b84c6d9, base 5600f87)

Read against `CLAUDE.md`, `.claude/agents.local.md`, `docs/CONTRACT.md` §5, `docs/DECISIONS.md` D5/D7/D9, `docs/HANDOFF.md`,
`docs/IDEAS.md`, `docs/RESEARCH.md` §7.5, the plan and its "Session decisions" (D-a..D-n), and my plan report. Code
checked for §5: `core/src/platform/{mod,proc_linux,windows}.rs`, `core/src/gamefind.rs`, `core/src/install/mod.rs`,
`core/src/pending_atomic.rs`, `core/src/dataaddon.rs`. Golden vectors not read (excluded by the brief).

**Verdict:** Yes: the PR is the piece-3 port the plan and D9 describe, with the session's decisions folded (contract
first, read-less minimisation D-d, no compatdata search stated as settled D-e, syncer out D-b). Scope is clean: nothing
from IDEAS' later/parked entries beyond the owner-directed Deck rules, nothing automating play (no restricted call,
no input, no game memory), no hub address, no instance data, no network, writes only to folders a caller passes in, and
the only folder created on its own is `Interface/AddOns`, which §5 now names. The §5 sentence matches the code except for
one word ("never" vs a 4 KiB read). Must fix: the doc-changes file restates the owner's "first user" as "first Linux user"
and files it under piece 6 (an owner question decided by wording); two Steam Deck commands are wrong or leak; one README
claim is false.

### 1. "First user" became "first Linux user, piece 6": the ordering question is answered by wording, not asked
- **What** — The owner said the father's Steam Deck is *the first user*; `doc-changes-needed.md:8` heads it "the first
  Linux user", `:28-31` puts the Deck under piece 6 (after piece 5's Windows release), and `companion-app/README.md:149`
  says "the first person to use the companion there".
- **Where** — `docs/reviews/companion-app-core-port-b/doc-changes-needed.md:8,28-31,38`; `companion-app/README.md:149`;
  bears on `docs/HANDOFF.md` pieces 5–6 order, D7 (`docs/DECISIONS.md:104-107`, "the work right after version one ...
  until then a ... Linux player ... does not show as in game"), and my plan report finding 1 ("whether a Linux build
  precedes the Windows release is asked, not assumed").
- **Why it matters** — If "first user" means what it says, a Linux build (and its packaging, autostart on SteamOS) must
  come before or with piece 5, which reorders the plan; if it means "first Linux user", nothing moves. The file the
  owner's session reads to update HANDOFF has already picked the second reading, so nobody asks.
- **Suggested resolution** — Quote the owner verbatim in §1 ("the father's Steam Deck is the first user", 2026-12-06,
  plus the launch quote), and add one explicit owner question: does the Deck get a Linux build before the Windows
  release (pieces 5/6 reordered, a D-entry superseding D7's "right after version one"), or after it? List
  `docs/DECISIONS.md:104-107` among the lines that no longer hold. Reword README:149 to "the first user, on a Deck".

### 2. Verify S3 cannot find the game where the README says it is
- **What** — `find / -maxdepth 9` stops at depth 9; `/home/deck/.local/share/Steam/steamapps/compatdata/<id>/pfx/drive_c/
  Program Files (x86)/World of Warcraft/_forever_` is depth 13 (an SD card library, `/run/media/...`, about 11).
- **Where** — `companion-app/README.md:160`.
- **Why it matters** — The one run on the Deck prints nothing for the expected location, and "no output" reads as "not
  installed there"; a second trip to the Deck follows.
- **Suggested resolution** — `find ~ /run/media -maxdepth 16 -type d -iname _forever_ -ipath '*world of warcraft*'
  2>/dev/null`.

### 3. Verify S1 prints whole command lines and invites a photo of them
- **What** — S1 turns all of `cmdline` into text (`tr '\0' ' '`) for Battle.net, Agent and Wine processes, and the
  section says "A phone photo of the terminal is fine".
- **Where** — `companion-app/README.md:151,158`; bears on `docs/CONTRACT.md` §5's own reason ("later arguments, which may
  carry launcher tokens").
- **Why it matters** — The verification step captures and passes around exactly what §5 says the companion never reads;
  a token in a photo in a chat or a PR comment is the leak §5 exists to prevent. The rules need only argv0.
- **Suggested resolution** — Print the first argument only: `c=$(tr '\0' '\n' < $p/cmdline 2>/dev/null | head -n1)`,
  and say "first argument" in the "Write down" column. Put the loop in a fenced block below the table: in the raw file
  its `\|` escapes are literal and break the `case` pattern for anyone copying from the source.

### 4. README says no test reads the real process list; one does
- **What** — `companion-app/README.md:60-61` "no test reads the real process list"; `core/src/platform/mod.rs:120`
  `the_host_source_can_be_asked` calls `host_process_source().processes()`, i.e. `ProcFs::system()` on `/proc`.
- **Where** — `companion-app/README.md:60-61`, `companion-app/core/src/platform/mod.rs:120-123`.
- **Why it matters** — `agents.local.md`'s rule: nothing claimed that is not so. Harmless on CI, but the sentence is
  what a reviewer of the seams relies on.
- **Suggested resolution** — Drop the test, or change the README to "only one smoke test asks the real source, and checks
  nothing it returns".

### 5. §5 says "never the later arguments"; the reader reads up to 4 KiB and discards them
- **What** — `docs/CONTRACT.md:413-417` promises the first argument "up to its first NUL, never the later arguments";
  `core/src/platform/proc_linux.rs:10,73-77` reads up to 4096 bytes of `cmdline` (later arguments included) into memory,
  then keeps the bytes before the first NUL.
- **Where** — `docs/CONTRACT.md:414-417`; `companion-app/core/src/platform/proc_linux.rs:10,68-78`.
- **Why it matters** — §5 is the privacy promise members are shown; it should be literally true of the code. Otherwise
  the sentence is narrow and honest: exe path and `comm` for every process (`proc_linux.rs:45-50`), `cmdline`/`cwd` only
  when `gamefind::worth_reading` (`gamefind.rs:166-176`: exe base name in `WINE_LOADERS` or `comm` equal to a game
  name), Windows fills `exe` only (`windows.rs:61-63`), macOS reads nothing, and the core stores nothing.
- **Suggested resolution** — Either word §5 as "keeps only the first command-line argument (up to its first NUL; the
  rest is dropped as it is read ...)", or read in small chunks and stop at the first NUL. The wording change is cheaper.
  Optional, for a member reading §5: "on a Steam Deck that is every Windows game and launcher running under Proton".

### 6. `doc-changes-needed.md` is missing four items
- **What / Where** —
  - `.claude/agents.local.md:84-86` invariant "writes only inside the two ForeverFriends addon folders" mirrors the old
    §5; it needs the `Interface/AddOns` clause and the Linux process facts (the specialist may not edit it).
  - `companion-app/README.md:30-31` "Every operating-system difference is a function in `app/src/platform.rs`" is false
    now that `core/src/platform/` exists (the specialist may fix this one in the PR).
  - `docs/DECISIONS.md:104-107` (see finding 1).
  - The crates for the PR body (`CLAUDE.md`: "named in its pull request's body"): `sha2`, `windows-sys` (Windows only),
    and dev-only `serde_json`, `tempfile` (`core/Cargo.toml`).
- **Why it matters** — The owner's session works from this file; a line not in it stays stale.
- **Suggested resolution** — Add the four lines; fix README:30-31 in the PR.

### 7. "Nothing of it is stored or sent" has no guard where piece 4 will look
- **What** — `ProcessFacts` derives `Debug` and its doc says nothing about §5; piece 4 brings `applog`.
- **Where** — `companion-app/core/src/gamefind.rs:26-38`; `docs/CONTRACT.md` §5.
- **Why it matters** — One `{:?}` in a log line breaks the §5 promise this PR added, and the reviewer of piece 4 has no
  pointer to it.
- **Suggested resolution** — One doc line on `ProcessFacts` / `ProcFs`: "§5: never logged, stored or sent; only
  `running`'s yes/no leaves the core."

### 8. Smaller gaps in "Verify on a Steam Deck"
- S4 (`README.md:161`) has no exact command; give one, e.g. `G='<path from S3>'; ls "$G"; ls "$G"/*/ | head -50`.
- S6 (`:163`) checks `~/.config/forever-friends`, a folder nothing creates yet and whose location the plan put out of
  scope (D9: the app's data folder is added to §5 later); it can only print "No such file". Drop it or ask only
  whether the home folder is writable.
- The father plays from Steam; likely Game Mode, while the list runs in Desktop Mode. Add: does he play in Game Mode,
  and if so repeat S1 there once (over `ssh deck@<ip>` from another PC if Konsole is not reachable). Ask S1's reader to
  note whether `exe`/`cwd` paths start with `/run/host` or another container path (Proton's runtime container).

## Decisions

- §5 widened: on Linux, exe path + `comm` of every process; argv0 and cwd of Wine loaders or name matches; may create
  `Interface/AddOns` — **recorded** (`docs/CONTRACT.md`, first commit, D-c); one word to fix (finding 5).
- The Deck is the first user; Wine/Proton detection pulled from piece 6 into piece 3 — **recorded in review file only**,
  reinterpreted as "first Linux user, piece 6" — **silent on the ordering** (finding 1).
- Read less: cmdline/cwd only for `WINE_LOADERS` or a name match — recorded (D-d, `proc_linux.rs:12-17`).
- Loader names and `Wow.exe` as unverified constants — recorded (`gamefind.rs:16-24`, README).
- Core does not search compatdata; whether setup may suggest a folder is open for piece 4/6 — recorded (D-e).
- Syncer not ported; `instance` ported, use left to piece 4 — recorded (D-b, doc-changes §2).
- `pending_wire` / `pending_atomic` as temporary stand-ins, swapped by piece 2 — recorded.
- Case-insensitive resolution, superset of Go — recorded (README "Case").
- Addon embedded by glob in `build.rs`; `.toc`/`.lua` marked `-text`; CI path filters widened — recorded (doc-changes §7).
- Golden vectors as Go↔Rust contract, frozen when `companion/` goes — recorded (doc-changes §5, README).
- `other-systems` CI job on Windows and macOS — recorded.
- macOS keeps `NoProcesses` and no case folding — recorded (`platform/mod.rs:18-24`).
- New crates `sha2`, `windows-sys` (+ dev `serde_json`, `tempfile`) — **not yet named for the owner** (finding 6).

## Follow-ups

- `CLAUDE.md` and `.claude/agents.local.md` "Toolchain" still say the Rust make targets "are to be added by piece 1";
  they exist (`Makefile` `rslint`/`rstest`). Stale before this PR.

## What carried it

Counting path depth for S3 against the compatdata path quoted two lines below it in the same README: the list is the only
evidence this piece will get from the Deck, so a command that silently finds nothing was worth more than any code read.
