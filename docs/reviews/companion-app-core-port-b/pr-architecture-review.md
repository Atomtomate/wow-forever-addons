# pr-architecture-review: PR #9, core port B (5600f87..b84c6d9, vectors excluded)

No layering script exists (`.claude/agents.local.md:51`), so I read the imports of every new module in
`companion-app/core/src` and followed them into their definitions. I held piece 2's head
(`origin/companion-app/core-port-a`, f4f9cc8) against the same files to check merge friction.

**Verdict:** The module shape honours the session's decisions:
- D-f: `gamefind` imports only `pathx` (`gamefind.rs:11`). `platform` imports `gamefind` and implements
  its trait (`platform/mod.rs:10`, `platform/proc_linux.rs:4`), never the reverse.
- D-g: `pathx` is public and documented (`lib.rs:11`, `pathx.rs:205-289`).
- D-h: the AddOns folder function is in core (`install/mod.rs:35-47`).
- D-i: the addon is embedded by glob, and the build fails with a sentence when the folder or `.toc` is missing
  (`build.rs:15-45`).
- D-j: the root `.gitattributes` pins the addon files (`.gitattributes:3-5`).
- D-k: test helpers are in `tests/golden_coreb/` (`tests/golden_coreb.rs:5-12`).
- D-m: the full workspace runs fmt, clippy and test on Windows and macOS (`companion-app.yml:49-71`).

One placement collides outright with piece 2 and has to be settled before the second merge. One seam convention
diverges from piece 2's. Three small cases answer the same fact in two places.

### 1. The golden vector folder is claimed by piece 2's generator too (must-fix before the second merge)
- **`companion-app/core/tests/golden_coreb.rs:18`, `Makefile:19-22`**: the vectors live in
  `core/tests/golden/coreb/`, which sits inside the root that piece 2's Go golden test treats as entirely its own.
- **The crossing:** piece 2's `companion/internal/golden/golden_test.go:42` sets `root = …/core/tests/golden`.
  Its `sink.finish()` (`golden_test.go:95-110`) walks the whole root.
  - In compare mode it reports every file it did not write as "stale". So `go test ./...` fails on every coreb
    vector, including in ci.yml's Go job and the `.githooks/pre-commit`.
  - In write mode (`make golden`, and piece 2's ci.yml step "Golden vectors are current") it deletes them,
    `coreb/.gitattributes` included.
  - The reverse direction is safe: this PR's `make golden-coreb` and `main_test.go` touch only `coreb/`.
- **The rule:** each generator owns the files it writes. Two generators that each own one folder must not have one
  of those folders inside the other's. D-k fixed `tests/golden/coreb/` assuming the root was shared, but piece 2
  made it exclusive.
- **The fix:** this is the coordinator's call, and it should be decided once for both sessions:
  - either piece 2's `finish()` walks only the top-level folders it writes (a few lines more in piece 2);
  - or coreb moves to a sibling root such as `core/tests/golden_coreb/vectors/`. That changes this PR's path
    constants, the Go `-out` default, the Makefile and the nested attributes file.

### 2. The new seam traits are not `Send + Sync`, but piece 2's seams are (should-fix, cheap)
- **`gamefind.rs:42` (`ProcessSource`), `install/mod.rs:27` (`AddonSource`), `platform/mod.rs:61-75`**:
  `host_process_source()` returns `Box<dyn ProcessSource>`, which is not `Send`.
- **The crossing:** piece 2's `lib.rs` (core-port-a) sets the crate's rule: "Every seam trait is `Send + Sync` …
  the app calls it from `spawn_blocking`". `Transport`, `Clock`, `Sleeper` and `KeySource` all declare it. The
  app cannot move a `Box<dyn ProcessSource>` into a `spawn_blocking` closure or keep it in Tauri managed state.
  After both merge, the crate's top doc would be false for these two traits.
- **The rule:** one seam convention per crate. Piece 4 copies whatever the first seams look like.
- **The fix:** declare `pub trait ProcessSource: Send + Sync` and `pub trait AddonSource: Send + Sync`, and return
  `Box<dyn ProcessSource + Send + Sync>`, or rely on the supertrait. `ProcFs`, `WindowsProcesses`, `NoProcesses`
  and `Embedded` already satisfy this, so it is a few tokens.

### 3. The pure `gamefind` asks which system it is on itself
- **`gamefind.rs:58-67`**: `Rules::host()` sets `fold_case: cfg!(windows)`. That is a second copy of
  `platform::case_fold_paths()` (`platform/mod.rs:32`), the function that owns this fact according to the
  `install` doc (`install/mod.rs:6-7`) and to D-f.
- **The crossing:** the host fact is decided inside the pure rules module, not by the OS module that owns it. If
  one of the two changes (the open question on macOS, `platform/mod.rs:29-31`), the other silently disagrees. It
  also breaks the stated invariant at `pathx.rs:7-8`: "[`Style::host`] is the only place the core asks which
  system it is on".
- **The rule:** D-f, "only the caller combines them with `platform::case_fold_paths()`". The OS facts belong to
  `platform`, which may import `gamefind`, not the reverse.
- **The fix:** move the constructor to `platform::host_rules() -> Rules<'static>`, built from
  `case_fold_paths()`, `Style::host()` and `GAME_EXE_NAMES`, and delete `Rules::host`. The code moves; it does not
  grow.

### 4. "Game folder → AddOns" is spelled in two modules
- **`dataaddon.rs:23-25`**: `data_dir(game)` resolves `["Interface", "AddOns", FOLDER_NAME]` itself.
  `install::addons_dir(game)` (`install/mod.rs:35-37`) is the function D-h created to own that join.
- **The crossing:** `dataaddon` reaches past the owner straight to `pathx::resolve_ci` (`dataaddon.rs:11`). The two
  sibling APIs are also asymmetric: `install::addon_dir(addons_dir)` (`install/mod.rs:50`) takes the AddOns folder,
  while `dataaddon::data_dir(game)` takes the game folder.
- **The rule:** D-h, one public core function owns the game → AddOns resolution. A fact should be obtained from
  its owner.
- **The fix:** make it `dataaddon::data_dir(addons_dir: &Path)`, which resolves only `FOLDER_NAME`, as
  `install::addon_dir` does. The caller passes `install::addons_dir(game)`. `dataaddon` must not import `install`,
  and does not need to. No code is added.

### 5. The game's executable names are configured in two seams
- **`platform/proc_linux.rs:19-42`**: `ProcFs` holds its own `exe_names`, which decide whether `argv0` and `cwd`
  are read. `Rules.exe_names` (`gamefind.rs:55`) holds the names that make a process count. Both default to
  `GAME_EXE_NAMES` but are set independently.
- **The crossing:** a caller that corrects the name after the Deck check (README "Verify on a Steam Deck") has to
  change it in two places. If it changes only `Rules`, `ProcFs` never reads the cwd of a non-loader process with
  the new name, and rule 3 (`gamefind.rs:196`) cannot match it.
- **The rule:** one holder per fact.
- **The fix:** one source. Either `ProcFs` takes its names from the `Rules` it serves (e.g.
  `ProcFs::new(root).with_exe_names(rules.exe_names)` documented as required), or `processes(&self, names: &[&str])`
  takes them per call. The second changes the trait, so it is a few lines more.

### 6. Merge friction with piece 2 beyond the three agreed files (coordinator, not this PR's defect)
- **Textual conflicts**, all trivial to resolve. The brief named only `Cargo.toml`, `Cargo.lock` and `lib.rs`.
  These are also hit:
  - `.gitattributes:3` (piece 2 appends at the same line);
  - `Makefile:1` (`.PHONY` in both);
  - `companion-app.yml:49` (piece 2 adds a `core` job at the same place).
- **CI duplication:** after the merge, piece 2's `core` job (Windows, macOS and Ubuntu, core-only) and this PR's
  `other-systems` job (Windows and macOS, workspace) overlap. `other-systems` covers the core job's clippy and
  tests on those systems. Keep one job and move piece 2's `--no-default-features` build step into it.
- **The stand-ins are not a pure `use` swap** (consequence of D-a's "copy Go's shapes"):
  - `pending_wire.rs:59` has `RosterChar.level: i64`, while piece 2's `wire.rs:165` has `u16`. So
    `tests/golden_coreb/dataaddon.rs:25` (`as_i64().unwrap()`) stops compiling after the swap.
  - `pending_atomic::atomic_write(path, data)` (`pending_atomic.rs:17`) differs from piece 2's
    `atomic_file::write(path, data, dir_mode, file_mode)`. Both keep the `.tmp` naming that `install::only_ours`
    relies on (`install/mod.rs:202-209`).
- **The fix:** whoever merges second changes the two call sites and one test line, and fixes the job overlap. The
  coordinator should put this list in the second PR's brief.

**Follow-ups**
- `companion-app.yml`: Windows and macOS now keep separate debug `target` caches (`cargo-other-*`) beside
  `cargo-build-*` and `cargo-installer-*`. With Tauri, these can approach the 10 GB repository cache limit and
  evict each other. Watch the first runs.
- `install/mod.rs:207`: the `.tmp` suffix is known by two modules as a bare literal. When piece 2's `atomic_file`
  lands, it could export the suffix as a constant.
- `.claude/agents.local.md:39-42`: the Rust layer rules are still "Go by analogy". Findings 2 and 3 show the two
  missing rules: seam traits are `Send + Sync`, and OS facts come only from `platform`.

**What carried it:** reading piece 2's `golden_test.go` `finish()` after seeing `vectors()` at
`tests/golden_coreb.rs:18`. Neither PR's diff shows the collision; it appears only when the two branches are read
together.
