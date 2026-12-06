# pr-architecture-review: plan read, piece 3 "core port B"

Plan `/tmp/claude-0/s/622723814966/scratchpad/plan-core-port-b.md` against `main` 5600f87. No layering script exists
(`.claude/agents.local.md`, "There is no layering script. Read the imports"); the Go imports and the Rust skeleton were read
directly (`companion/internal/*`, `embed.go`, `companion-app/core/{Cargo.toml,src/lib.rs}`, both workflows, `Makefile`).

**Verdict:** The shape is sound and mostly faithful: a pure core with a root-path seam, polling instead of a notify crate,
a process-snapshot seam, a Go generator under `companion/` (forced by Go's `internal` rule, so correctly placed), and a
staleness test that rides the existing `go test ./...`. Six placement or direction gaps need fixing before code. Four
of them are cheap sentences in the plan. Two decide where a kind of thing lives, and the app (piece 4) will copy that.

### 1. Which way `gamefind` and `platform` point is not fixed
- **Plan §2 (platform row), §3 "Processes", §8 step 6.** `ProcessFacts` and `ProcessSource` are listed under both
  `gamefind` and `platform`. Nothing says which module defines them, or who builds `Rules { style, fold_case }`.
- **The crossing:** `gamefind::running(&[ProcessFacts], …)` needs the type. If it lives in `platform`, then pure `gamefind`
  imports the OS module (`windows-sys`, `/proc`). If `Rules` takes `fold_case` from `platform::case_fold_paths()`, the
  same happens. In Go the two packages never import each other: `gamefind.Running(images []string, …, foldCase bool)`
  (`gamefind.go:50`), `platform.ListImages() []string`, and `app` joins them (`app/run.go:72`, `app/env.go:34`).
- **The rule:** overlay, "logic lives in packages … that do not reach for … except through what the caller passes in". A
  pure module must not import the OS module.
- **The fix:** define `ProcessFacts`, `ProcessSource` and `Rules` in `gamefind`. `platform` implements the trait and
  imports `gamefind`, never the other way. `install::is_link` and `install` keep `fold_case: bool` as a parameter, as Go
  does (`install.go:107,150`). Only the caller combines them with `platform::case_fold_paths()`. Adds one sentence.

### 2. `pathx` is private, but its types are in public signatures and the app needs its resolver
- **Plan §2 (`lib.rs` "plus a private `pathx`"), §3 "Paths are strings with a style", §3 "`is_dir`".**
- **The crossing:** `gamefind::{normalize,running}` and `Rules` take `pathx::Style`, so a public function names a type in a
  private module. The app can then neither name `Style` nor call `Style::host()`. §3 says "the app passes one built on
  the case-insensitive resolver", but the app cannot reach a private module.
- **The rule:** a type that callers must construct has to be reachable by them. Otherwise piece 4 copies the resolver into
  the Tauri shell, and the case rules end up in two places.
- **The fix:** make `pathx` public (or re-export `Style` and the resolver) and document its items. Better still, give core a
  ready `is_dir_ci(&Path) -> bool` so the app does not compose one. Adds a few lines.

### 3. Nobody owns "game root → `Interface/AddOns/<name>`, resolved and created in the game's casing"
- **Plan §4.4 "Case:".** It states the behaviour but names no function or module. `install(src, addons_dir, …)` and
  `dataaddon::write(dir, …)` take a finished directory, as in Go.
- **The crossing:** in Go the join and `MkdirAll` belong to the app (`app/setup.go:215-216`, `app/run.go:66`,
  `app/remove.go:112`). Ported literally, piece 4 joins `"Interface","AddOns"` in the shell. Then the case-insensitive
  rule, which is core logic tested on a temp tree, is either skipped or reached for from outside core.
- **The rule:** CLAUDE.md, "Pure logic … lives in files with no client globals"; the brief, "paths resolved
  case-insensitively …, missing folders created in the game's casing". This is a decision about where a kind of thing
  lives, and every later caller will copy it.
- **The fix:** add one public core function, e.g. `install::addons_dir(game: &Path) -> PathBuf` (with
  `dataaddon::dir(game)` built on it). Write down the resolver's contract:
  - it returns the existing prefix in the disk's casing plus the remaining components in canonical casing;
  - it never creates anything (the atomic write's `create_dir_all` does, as Go's `atomicfile.Write` does, `atomicfile.go:14`);
  - it folds ASCII only;
  - it looks for the exact name first.

  Adds code. `savedvars::read` already resolves internally, which is consistent with this.

### 4. `build.rs` cannot `#[path]`-include `toc.rs` as described
- **Plan §2 (install row: "`toc.rs` has no dependencies, so build.rs can `#[path]`-include it"), §4.4.**
- **The crossing:** `parse_toc` needs Go's `path.Clean` (`install.go:51`). The plan puts `path.Clean` in `pathx.rs`
  (§2 last row, §8 step 2). So `toc.rs` would `use crate::pathx`, and that does not resolve inside a build script.
- **The rule:** a file a build script includes by path must be closed over its own imports.
- **The fix:** do one of two things.
  - Put the slash-only `path.Clean` in a dependency-free file (e.g. `pathx/slash.rs`). `pathx` and `build.rs` both include
    it, and `toc.rs` keeps its error type local.
  - Or drop the build-time parse: glob `*.toc`/`*.lua` as `embed.go:11` does, and keep Go's run-time check plus the
    embedded test.

  Either way, write it down. The first adds a file.

### 5. Embedded bytes depend on how git checked out the files
- **Plan §4.4 "Embedding", §7.** `build.rs` runs `include_bytes!` on `addons/ForeverFriends/*`.
- **The crossing:** `windows-latest` checks out with `core.autocrlf=true`, and the root `.gitattributes` only pins
  `companion/**/testdata/**`. So the installer job (Windows, `companion-app.yml` "installer") embeds CRLF Lua/toc. A Linux
  build embeds LF. Builds from different OSes then show each other as "Repaired" (any byte differs, `install.go:201`). The
  nested `tests/golden/coreb/.gitattributes` does not cover this.
- **The rule:** a build input should be the same bytes on every builder. Go's embed has the same exposure, but its
  releases were not built on Windows. This plan adds the Windows build.
- **The fix:** add `addons/ForeverFriends/*.lua` and `*.toc` with `-text` (or `eol=lf`) to the root `.gitattributes`. This
  touches a shared root file, so tell the coordinator so piece 2 does not edit the same line blind.

### 6. Friction with piece 2: the stand-in's shape and the shared test helper
- **Plan §0.1, §2 (`pending_wire`), §5 "Rust side", §8 step 2 ("canonical emitter in `tests/common/`").**
- **The crossings:**
  - (a) "Whichever PR merges second swaps the `use` lines" only holds if `pending_wire::{Character,Skill,Roster,…}` match
    piece 2's `wire` field for field: names, integer widths, `Option` vs default, and `String` vs bytes (§4.2 already
    chooses `String` plus `go_lossy`). The plan copies Go's shapes, not piece 2's.
  - (b) `atomic_write` sits in a module named for wire types. It is also needed by `install`: `install.go:17,242` imports
    `atomicfile`, but §0.1 lists only `dataaddon`. Its `.tmp` naming is load-bearing for `onlyOurs` (`install.go:214`).
  - (c) `companion-app/core/tests/common/mod.rs` is the conventional helper path. A parallel session adding its own golden
    test will reach for the same file, which gives an add/add conflict.
  - (d) The session decided on "private copies", but §2 lists `pub mod pending_wire`. It has to be public because
    `Snapshot` and `dataaddon::write` carry these types publicly.
- **The rule:** brief, "both touch `core/Cargo.toml`, `Cargo.lock`, `core/src/lib.rs` (keep minimal)". Merge friction
  should stay limited to those three files.
- **The fix:**
  - Before step 2, the coordinator gets piece 2's `wire` type definitions and the stand-in copies them exactly.
  - Split the I/O stand-in from the types (e.g. `pending::{wire, atomicfile}`) and name `install` as a user of the
    atomic write.
  - Namespace the Rust helper as `tests/golden_coreb/canon.rs` (with `mod` from `tests/golden_coreb.rs`).
  - State that `pending_wire` is `pub` and `#[doc(hidden)]` until the swap.

### 7. Behaviour the plan does not map, which the vectors must pin
Faithfulness, as the brief asks. This one needs no restructuring, only cases added to §5.
- `parse.go:305-307`: table items need **no** separator, so `{1 2}` and `{a=1 b=2}` parse. §4.1 says "Separator: `,` or
  `;`", which reads as required.
- `parse.go:272-287`: `[expr]` keys can be `nil`, a bool or a table (`[nil]=1`, `[{}]=1`). The canonical form handles
  them; add a case.
- `read.go:162`: inside one file, a repeated character key is overwritten by the **later** entry whatever its `seen`.
  Only the cross-file merge is "strictly greater wins" (`read.go:53`). §4.2 describes only the second rule.
- `read.go:41`: Go's glob `*` matches dot-directories and plain files (a file is then skipped silently). The Rust
  account-folder walk should do the same.
- §4.2 cites `read.go:348–496`, but `read.go` has 165 lines. The cites there should be `read.go:17,41-74,76-100,102-108,112-165`,
  so the specialist can follow them.
- `File.path` must stay relative and forward-slashed, in the disk's casing (Go: the glob result, `read.go:45`), for the
  `read/*/want` vectors to compare.

### 8. CI proves less than the brief's bar on Windows and macOS
- **Plan §7.** The new `core` job runs `clippy -p forever-friends-core` and `test -p forever-friends-core` on Windows and
  macOS. The brief's bar is "`make rslint rstest` green on Linux/Windows/macOS", and those targets are workspace-wide and
  include `cargo fmt`.
- **The fix:** either say plainly that core-only is the bar off Linux (the app crate already builds on macOS in `build`
  and on Windows in `installer`), or run the make targets. One line either way.

Confirmed as right, no change: the generator at `companion/cmd/golden-coreb` (`tools/` cannot import `companion/internal`);
the staleness test inside `go test ./...`, Linux-only, with `ci.yml` untouched (that job has no path filter); the nested
`* -text`; polling plus fingerprint taken from the open handle (`read.go:82-86`); the lock per OS (std `try_lock` is
`flock` on Unix, and share mode 0 with error 32 on Windows, which keeps the old Go and new Rust holders mutually
exclusive); `is_link` keeping the canonicalize fallback; the `Atoi` clamp; CRLF in `\`-escapes and the toc; RE2's
`(?m)$` not matching before CR, with only the first `written` match consulted (`dataaddon.go:112`); the `ParseFloat`
range check; per-byte U+FFFD; the crate list (all four are already in `Cargo.lock`); and the `companion-app.yml` path
additions for `addons/ForeverFriends`.

**Follow-ups**
- `.claude/agents.local.md`: the Rust layer rules are still "Go by analogy". Findings 1 to 3 show which rule is missing:
  "pure modules do not import the OS module; core owns path resolution". Piece 1 or 2 should write it down.

**What carried it:** reading `app/setup.go:213-226` and `app/run.go:66-77`. They show that Go keeps the joins of
`Interface/AddOns` and of `ListImages` with `Running` in the app, which the plan's module table does not show.
