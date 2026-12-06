# pr-direction-review: plan read, piece 3 "core port B"

Plan: `/tmp/claude-0/s/622723814966/scratchpad/plan-core-port-b.md` (impl-director, on `main` 5600f87). Read against
`CLAUDE.md`, `.claude/agents.local.md`, `docs/DECISIONS.md` D5, D7–D9, `docs/CONTRACT.md` §5, `docs/HANDOFF.md`
(plan of pieces), `docs/IDEAS.md`, `docs/RESEARCH.md` §7.5, `companion/README.md`, `companion-app/README.md`,
`companion-app/core/src/lib.rs`. No code exists yet; plan lines stand in for `file:line`.

**Verdict:** Yes in substance: the port is the piece-3 job D9 and `docs/HANDOFF.md` describe, it stays out of piece 2,
builds nothing from IDEAS' later/parked entries, automates nothing (D5), and keeps the core's seams (`lib.rs`'s "only
through what the caller passes in"). Two things must be settled before code: the Steam Deck as first user is a
direction change that exists nowhere in the repository, and the plan's route for the §5 change contradicts both the
brief and the contract-first rule. Three smaller items follow.

### 1. "A Steam Deck (Proton) is the first user" is an unrecorded reordering of the plan of pieces
- **What** — The plan builds Proton/Wine game detection (§4.6 rules 2–3, the Proton fixtures, `ProcFs` reading
  argv0/comm/cwd, plan lines 158–182) in piece 3, on an owner fact of 2026-12-06 that no file in the repository holds.
- **Where** — Plan §4.6, §3 "Processes", decision 5; bears on `docs/HANDOFF.md` piece 6 ("macOS and Linux (the
  `docs/IDEAS.md` entry ...)"), `docs/IDEAS.md` "Companion on macOS and Linux ... piece 6", D7's platform paragraph
  ("Windows is the supported platform for version one"), and `companion-app/README.md:25` ("Windows first").
  `grep -i deck` over the docs finds nothing.
- **Why it matters** — Pulling the Linux half of piece 6 into piece 3 is allowed (HANDOFF: "the owner can reorder or
  cut it"), but a reorder nobody wrote down is the silent-decision case. If the Deck is really the first user, more
  follows than detection: a Linux build reaching a member before piece 5's Windows release, autostart on SteamOS
  (piece 6), and what "first release that reaches friends" (piece 8) means. A reviewer of piece 4 or 5 will hold the
  code to "Windows first" and find this PR off-plan.
- **Suggested resolution** — The PR body states the owner's words and date verbatim and lists, for the coordinator
  session (which may edit them): a new D-entry (or a HANDOFF line) saying the Deck is the first user and what that
  moves (at least: Linux game detection from piece 6 into piece 3; whether a Linux build precedes the Windows release
  is asked, not assumed); the IDEAS Linux entry's status; `companion-app/README.md:25`. The plan should say in §0 that
  this is a recorded owner direction, not a brief preference — today it appears only as "decision of the brief".

### 2. The §5 change: plan, brief and `CLAUDE.md` disagree on where it happens
- **What** — Plan decision 3 (line 14–16) has "the session add a clarifying sentence to §5 before code"; the brief
  says this session lists §5 changes in the PR body instead; `CLAUDE.md` says a change to what the companion may read
  "changes it there first", and `.claude/agents.local.md` says `docs/CONTRACT.md` is direction the session changes.
- **Where** — Plan §0.3, §4.6, step 6; `docs/CONTRACT.md` §5 ("looks at which programs are running, and at nothing
  inside them"; "nothing else about the PC").
- **Why it matters** — Reading every process's `cmdline` and `cwd` is more than "which programs" by any plain reading
  (a cmdline is something the program was given; a cwd is where it is). The plan's own reason for truncating at read
  time — "the launcher may pass login tokens in later arguments" — shows this is a privacy boundary, i.e. exactly what
  §5 exists to fix in writing. Code that reads more than §5 permits, merged with only a PR-body note, is a §5
  violation on `main` until another session catches up.
- **Suggested resolution** — The coordinator decides one of two, and the plan names which: (a) the coordinating
  session edits §5 in this PR's first commit (CONTRACT is not on the brief's do-not-edit list; the brief's "PR body
  instead" then applies only to the four named files), or (b) §5 stays and this PR merges only after a §5 PR. Either
  way the owner sees the sentence, because it widens what the program looks at on members' PCs. Proposed wording to
  put to the owner: "On Linux it also reads, for each running program, the name the program was started under, its
  short name and its working folder, keeps only those, and never stores or sends them."

### 3. Read less than the plan reads — a minimisation the §5 sentence can then promise
- **What** — `ProcFs` reads `exe`, `cmdline`, `comm` and `cwd` for every pid (plan lines 50–51, 181–182), though rules
  2–3 need argv0 and cwd only for processes run by a Wine loader.
- **Where** — Plan §3 "Processes", §4.6 `/proc` reader; `docs/CONTRACT.md` §5.
- **Why it matters** — The narrower the read, the narrower the §5 sentence and the less a reviewer of the §5 change
  has to accept. Reading cmdline/cwd of the member's browser, password manager and shell serves no rule.
- **Suggested resolution** — Read `exe` (and `comm`) for all; read `cmdline` (bounded, to the first NUL) and `cwd`
  only when `exe`'s base name is a Wine loader (`wine64-preloader`, `wine-preloader`, `wine64`, `wine`) or `comm`
  matches an `exe_names` entry. Keep it table-driven; add the loader list to the same `const` block as `Wow.exe`,
  marked unverified. A Proton fixture with a non-Wine process carrying a hostile cmdline pins that it is not read.

### 4. "The game folder is always chosen by the member" settles a piece-4/6 UX question inside a core port
- **What** — Plan line 155: "Nothing looks in `compatdata` ... guessing is not possible anyway."
- **Where** — Plan §4.5; D9's "absolutely painless adoption"; `docs/HANDOFF.md` piece 4 (first-run setup, folder
  picker) and piece 6.
- **Why it matters** — On a Deck the folder is several hidden levels deep under `~/.local/share/Steam/steamapps/
  compatdata/<id>/pfx/drive_c/...`; asking a reluctant friend to pick it in a file dialog is the "home built" feel
  D9 rules out. Scanning `compatdata/*/pfx/drive_c/Program Files*/World of Warcraft/_forever_` is cheap and §5-neutral
  (directory names only). Whether to do it is not this piece's to decide, but the plan words it as settled.
- **Suggested resolution** — Reword to "not in this piece: whether `game_candidates` searches Steam's compatdata on
  Linux is piece 4/6's", and list it in the PR body as an open point. No code change.

### 5. Docs this PR makes stale, to be listed in the PR body (session cannot edit most of them)
- **What** — The plan's step 8 names only `companion-app/README.md` and "items for HANDOFF".
- **Where / lines that no longer hold once merged** — `docs/HANDOFF.md` piece 3 ("the sync loop" is not in it,
  decision 2) and piece 6 (Linux detection logic now exists); `docs/IDEAS.md` "Companion on macOS and Linux"
  ("nobody has tried it" — the rules exist, unverified); `docs/RESEARCH.md` §7.5 item 10 ("as open as
  `companion/README.md` says"); `companion-app/README.md:25` ("Windows first", see 1); `docs/CONTRACT.md` §5 (see 2).
  `companion/README.md` "Other systems" stays true (it describes the Go program) and needs nothing.
- **Why it matters** — HANDOFF is what the next session reads first; a piece 3 marked done with its sync loop missing
  is a milestone claiming done while something it promised is absent.
- **Suggested resolution** — The PR body carries one line per file with the replacement wording; the plan's step 8
  says so. Also say there that after piece 5 removes `companion/` the golden vectors become frozen fixtures with no
  generator (the staleness test goes with it) — a one-line note in `companion-app/core/tests/golden/coreb/`'s README
  or the core README section.

## Decisions

- Steam Deck/Proton is the first user; Linux game detection pulled from piece 6 into piece 3 — **silent** in the repo
  (finding 1).
- The companion reads argv0, `comm` and `cwd` of running programs — **recorded in the plan, route unresolved**
  (finding 2); minimisation open (finding 3).
- The sync loop leaves piece 3, owner to say piece 4 or 3b — recorded (plan §0.2); HANDOFF to be updated (finding 5).
- Private stand-ins for piece-2 types in `pending_wire.rs`, swapped by whichever merges second — recorded (brief;
  plan §0.1 still lists "coordinator says which merges first": drop it, the brief settled no-stack).
- `instance` lock ported, its use left to piece 4 — recorded.
- Case-insensitive path resolution, a superset of Go's case-sensitive glob — recorded (brief, plan §4.2); say it in a
  code comment as a deliberate deviation from the reference.
- Missing embedded file becomes a build failure; a listed `.xml` is now carried — recorded (plan §4.4).
- Ties Go leaves to map order are broken by key — recorded (plan §4.2).
- Problems compared by kind, not Go's message text — recorded.
- macOS keeps `NoProcesses` and `case_fold_paths() == false` — recorded; consistent with piece 6.
- Client executable name under Proton, `Wow.exe`, unverified — recorded, owner question (plan §0.5).
- No search of Steam's compatdata for the game folder — **taken as settled** (finding 4).
- Go generator added under `companion/cmd/` — recorded; standard library, within `companion/`'s rules.
- New `core` CI job on Windows and macOS; `ci.yml` untouched — recorded.

## Follow-ups

- `companion/internal/atomicfile/atomicfile.go:14` creates `Interface/AddOns` when missing, which is a write outside
  the two folders §5 names; the port keeps it (plan §4.4). Pre-existing; worth one §5 clause ("and their parent
  folders if missing") when §5 is next edited.

## What carried it

`grep -i deck` over the docs at the start: the brief's premise had no home in the repository, which turned finding 1
from a nuance into the main point.
