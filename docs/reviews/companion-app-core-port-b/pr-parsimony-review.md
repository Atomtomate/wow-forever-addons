# pr-parsimony-review: PR #9, core port B (5600f87..b84c6d9)

Paths are relative to `companion-app/core/` unless they start with `companion/`, `.github/` or
`companion-app/README.md`. Read first: `CLAUDE.md`, `.claude/agents.local.md`, the plan and its
final decisions D-a to D-n, `docs/CONTRACT.md` §5, `companion-app/README.md`.

**Verdict:** about right for the behaviour ported; the vector set is not excessive (452 files but
about 71 KB, one case is two small files). The weight is in three places: about 390 lines of Rust
unit tests restate a golden vector row one for one; a few seams and knobs nobody uses
(`exe_names`, `case_fold_paths`, `Lock::release`, `embedded::files()`); a duplicated path cleaner.
No blocker. Findings 2 and 3 are worth doing before merge because they shrink public surface that
piece 4 starts using.

## Findings

### 1. Unit tests that repeat vector rows, in five modules

- **What** — The Go-ported unit tests assert what a golden vector already pins, case for case:
  - `src/savedvars/parse_tests.rs:26-75,119-142` (`escapes`, `forms_the_client_does_not_write...`,
    `long_comment_opener...`, `malformed_input...`, `crlf_reads_like_lf`, `numbers_follow_go...`, about 70 lines):
    every input is a case under `golden/coreb/savedvars/parse/` (`long-bracket`, `number-hex`, `crlf-*`, `number-1e999`...).
  - `src/savedvars/read_tests.rs:35-111` (`merge_newer_seen_wins`, `upload_caps`, `partial_and_foreign_files`,
    about 75 lines): `companion/cmd/golden-coreb/read.go:76-82,92-100` builds the same trees, `caps` with the same 51/65/41.
  - `src/dataaddon_tests.rs:109-148,156-216` (`quote_form`, `render_numbers...`, `write_only_when_different`,
    `a_crlf_file_is_rewritten`, `written_line_forms`, `toc_copies_interface`, about 100 lines): `quote.want`, `render/*`,
    `write/001-015`, `toc*.want`.
  - `src/install/tests.rs:43-91,109-149,207-227,263-276` (`toc_parse_and_refusals`, `version_compare`, `fresh_install`,
    `an_interrupted...`, `older_replaced...`, `same_repaired...`, `newer_left_alone`, `foreign_folder`,
    `subfolders_are_kept...`, about 125 lines): `install/toc` (26), `versions.want`, `install/state` (25, same names).
  - `src/pathx.rs:295-316` `slash_clean_matches_go`: 15 rows, a subset of `install/clean.want` (36 rows through the
    same function, `tests/golden_coreb/install.rs:222-232`).
- **Why it recurs** — Yes. The plan's recipe for pieces 4 and 6 is "golden plus ported unit tests", so the next port
  copies the shape. After piece 5 the vectors are frozen; each restated row is a second place to edit on regeneration.
- **The smaller version** — Vectors stay as the proof of Go parity. Keep unit tests for what a vector cannot show:
  failure injection (`toc_written_last...`, `a_write_that_fails...`), panics (`every_prefix...`, `mutated_inputs...`),
  permissions, the junction, the lock, the fake `/proc`, casing on a real tree, `hash`, `ensure_empty`, `go_lossy`.
  Delete the rest. Nothing is merged or parametrised; a duplicate assertion goes.
- **Net effect** — about -390 lines of tests; a behaviour change is one vector edit plus a regeneration. Counter-argument:
  the tests read better than `.want` files and outlive Go. If the owner wants that, keep one readable test per
  behaviour and drop the extra rows (`version_compare` has 11 rows against 23 vectors, `written_line_forms` 10).

### 2. A knob nobody turns: `exe_names` through `Rules`, `ProcFs`, `worth_reading`

- **What** — The game's executable names are configurable at four levels: `Rules.exe_names` (`src/gamefind.rs:54-55,64`),
  the `names` parameter of `worth_reading` (`:164`), `ProcFs.exe_names: Vec<String>` plus `with_exe_names`
  (`src/platform/proc_linux.rs:21,29,38-42`) and a per-process `Vec<String>` to `Vec<&str>` copy (`:51`). Every caller
  passes `GAME_EXE_NAMES` (also `tests/golden_coreb/gamefind.rs:43`). The README says the Deck run "corrects the
  constants" in place (`companion-app/README.md:~165`), not through configuration.
- **Why it recurs** — `WINE_LOADERS` is already a bare constant (`:166`); the knob invites the same for it.
- **The smaller version** — `Rules { style, fold_case }`; `worth_reading` and `running` read `GAME_EXE_NAMES`; keep
  `name_matches`'s argument private for the 15-byte test at `:422-426`; `ProcFs { root }`, no builder.
- **Net effect** — about -22 lines; `Rules::host()`, the test constructors (`:259-273`) and the harness lose a field.

### 3. `pathx::clean_slash` and `clean_windows` are one algorithm twice

- **What** — `src/pathx.rs:44-91` and `:123-178` are the same lexical-clean loop (rooted, `dotdot`, pop on `..`, emit
  segment), differing only in which bytes separate and which is written. Go has one function (`filepath.Clean`,
  parametrised on the separator test); this port has two 50-line copies.
- **Why it recurs** — A fix to `..` handling must be made twice, and the Go vectors only exercise the slash copy.
- **The smaller version** — `fn lex_clean(b: &[u8], is_sep: fn(u8) -> bool, sep: u8) -> Vec<u8>`; `clean_slash` calls it
  with `/`; `clean_windows` splits `volume_len`, calls it with both separators and `\`, rejoins. One concept (clean with
  a separator set), no flag argument.
- **Net effect** — about -40 lines; the Windows style runs through the code the Go vectors prove.

### 4. Members and tests that cannot fail

- **What** — one unit each, a pattern together:
  - `src/platform/mod.rs:119-123` `let _ = host_process_source().processes();` asserts nothing; `:113-117` asserts
    `Vec::new().is_empty()` and `case_fold_paths() == cfg!(windows)`, the function's own body. `case_fold_paths`
    (`:29-34`) also duplicates `Rules::host().fold_case` (`src/gamefind.rs:63`): two homes for "Windows folds case".
  - `tests/golden_coreb/install.rs:316-319` `Foreign.kind() == "foreign"`; the 25 state vectors already go through
    `kind()` (`:299`).
  - `src/install/embedded.rs:414-421` re-tests what `build.rs:41-47` fails the build on (toc present) and that a sort
    is sorted; `:8-10` `pub fn files()` has that one caller.
  - `src/instance.rs:38-41` `Lock::release` is `drop`; callers are `:109-110` only.
  - `src/install/mod.rs:341` `n.is_empty() || n == "." || n == ".."` is dead behind
    `Path::new(n).file_name() != Some(OsStr::new(n))` (checked: `file_name()` is `None` for `""`, `.`, `..`).
  - `src/savedvars/read_tests.rs:221` accepts `Some(Syntax(_)) | None` for the at-cap half; `:231` asserts std's behaviour.
- **Why it recurs** — Moderately: macOS in piece 6 adds to `platform`, and this test style is what it will copy.
- **The smaller version** — Delete them; pick one home for the fold flag (`case_fold_paths` or `Rules::host`).
- **Net effect** — about -35 lines and one fewer duplicate statement of the case-fold rule.

### 5. `build.rs`: checks that cannot fire, redundant rerun lines

- **What** — `build.rs:19-25` fails if `CARGO_MANIFEST_DIR` or `OUT_DIR` is unset; cargo always sets both
  (`env!("CARGO_MANIFEST_DIR")` also works in a build script). `:34` and `:50` emit `rerun-if-changed` for the folder
  and for each file; cargo scans a directory recursively, so the per-file lines add nothing.
- **Why it recurs** — No.
- **The smaller version** — `Path::new(env!("CARGO_MANIFEST_DIR")).join("../../addons/ForeverFriends")`,
  `env::var_os("OUT_DIR").unwrap()`, one `rerun-if-changed`. Keep the three `fail()` messages a person can hit.
- **Net effect** — about -12 lines.

### 6. CI: `other-systems` is the `check` job pasted

- **What** — `.github/workflows/companion-app.yml:52-71` repeats checkout, rustup, cache, fmt, clippy, test from `:24-50`;
  the Linux job differs by two steps (core alone, GUI libraries).
- **Why it recurs** — Yes for every OS or toolchain added; the `build` job at `:73` already uses a matrix.
- **The smaller version** — one job, `matrix.os: [ubuntu-latest, windows-latest, macos-latest]`,
  `if: runner.os == 'Linux'` on the two Linux-only steps; the cache key already holds `runner.os`.
- **Net effect** — about -18 lines, one place to change the Rust commands.

### 7. A rule stated at many sites (prose)

- **What** — "expected, not yet observed on a device" is at `src/gamefind.rs:16,22,126,180,183,309`, in three test names
  (`:326,338,346`), `companion-app/README.md:63,154` and `doc-changes-needed.md:30`. "Temporary: replaced by piece 2's
  `wire`" is on all 9 items of `src/pending_wire.rs:10-73` although the module doc `:1-8` says "each item"; same in
  `pending_atomic.rs:1,14`. "Vectors become frozen when `companion/` goes" is in `companion-app/README.md:54-55`,
  `companion/cmd/golden-coreb/main.go:15-16`, the Makefile comment and `doc-changes-needed.md:50-60`. README
  `:51-64` ("Things to know") re-tells `pathx.rs:1-12` and `gamefind.rs:1-9`.
- **Why it recurs** — Yes: each later piece copies the marker, and the copies drift when the Deck run corrects constants.
- **The smaller version** — Say the caveat once in the `gamefind.rs` module doc and once on the two constants that will
  change (`GAME_EXE_NAMES`, `WINE_LOADERS`); drop it from per-function docs and test names. In `pending_wire.rs` keep the
  module doc, drop the 9 prefixes (the swap deletes the module). Replace README bullets that repeat module docs with a
  pointer. D-a asked for per-item markers; the module doc and the `pending_` name carry the same information.
- **Net effect** — about -25 lines of prose; a correction touches 3 places, not 12.

### 8. Test harness: the double assertion

- **What** — `assert_eq!(show(a), show(b), ..); assert_eq!(a, b, ..)` appears 8 times (`tests/golden_coreb.rs:38-46,56-58`;
  `golden_coreb/dataaddon.rs:60-61,86-92`; `golden_coreb/install.rs:203-204,309-310`) only to get a short diff.
- **Why it recurs** — Yes: pieces 4 and 6 add golden files that copy the pair.
- **The smaller version** — `fn same(got: &[u8], want: &[u8], what: impl Display)` in `tests/golden_coreb.rs`, panicking
  with the truncated text; call it in the 8 places.
- **Net effect** — about -16 lines; the failure message is made in one place.

## Follow-ups

- `companion/cmd/golden-coreb/main_test.go` (68 lines): `make golden-coreb && git diff --exit-code -- companion-app/core/tests/golden/coreb`
  in the Go CI job does the same in two lines and catches untracked vector files; it loses the local `make gotest`
  catch. Generator and test go in piece 5 anyway; the owner may prefer to keep it.
- `docs/reviews/companion-app-core-port-b/doc-changes-needed.md` (75 lines): sections 1 and 4 restate the README Deck
  section and `gamefind.rs` docs, section 7 the workflow comment and the `build.rs` message. It is dead once the owner
  applies it; the PR body could carry sections 2, 3, 5, 6 only.
- `companion/cmd/golden-coreb/gamefind.go:174-205`: 20 rows repeat `[]string{game + "/Interface"}`; generator is temporary,
  not worth acting on.

## Considered and left alone

- Vector count and layout: per-case files diff one case at a time; total size is small; near-duplicates
  (`no-equals`/`no-equals-2`, `bare-name-value`/`bare-name-prefix`) pin separate branches.
- `sha2`, `windows-sys`, `tempfile`, `serde_json` (dev only): each is needed; no crate to remove.
- `ProcessSource` (3 implementers plus fakes), `AddonSource` (Embedded plus test maps), public `resolve_path_ci`/`is_dir_ci`
  with no core caller yet: bought by D-f and D-g. `MapSource` twice (7 lines): an integration test cannot see the unit one.
- `render`'s empty-members branch (`src/dataaddon.rs:60-63`): needed for byte parity with Go.

## What carried it

The plan's final decisions section: D-a, D-d, D-f, D-g said which seams were bought on purpose, so they were not raised.
Finding 2 is the one place where D-d's "list of loader names" became a configurable parameter that nothing asks for.
