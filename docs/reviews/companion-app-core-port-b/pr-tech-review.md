# pr-tech-review: PR #9 `companion-app/core-port-b` (b84c6d9 against 5600f87)

**Verdict:** Changes needed. One must-fix: the PR's own new CI job is red on `windows-latest` and
`macos-latest`. Six library tests fail there, and because `cargo test` stops at the first failing
test binary, the golden suite has never run on either system. Behind the same root cause there
is one real defect on macOS that diverges from Go. The parser, reader, dataaddon, toc, version,
clean and install-state ports match the Go reference. I checked this by reading both sides, by
running the 12 golden and 86 unit tests here (all green on Linux), and by a differential fuzz of
the Go and Rust parsers: 200,000 random number and table inputs plus directed float edges
(`1e999`, `1e-400`, subnormals, 1000-digit mantissas, huge exponents), with no difference. I
found no `unwrap`, `expect` or panicking index outside tests; every slice in `pathx`,
`gamefind`, `toc` and `go_lossy` sits on an ASCII boundary or is length-checked. Recursion is
bounded by `MAX_DEPTH` on every path, `[` keys included.

### 1. Case-insensitive lookup returns the requested spelling on case-insensitive volumes; CI red on Windows and macOS
- **file:line** `companion-app/core/src/pathx.rs:219`: `lookup_ci` first probes
  `dir.join(name).symlink_metadata()`. On NTFS and on default APFS that probe succeeds for any
  casing, so `lookup_ci`/`resolve_ci` return the casing the caller passed, not the disk's. That
  breaks the documented contract at `pathx.rs:256-257` ("the existing prefix comes back in the
  disk's casing") and `savedvars/read.rs:66` (`File::path` "in the casing the disk has").
- **Failure:** check runs `other-systems (windows-latest)` (job 146069518012) and
  `other-systems (macos-latest)` (job 146069517974) on b84c6d9 both fail with the same six tests:
  `pathx.rs:364` (got `.../Interface/AddOns/...`, want `.../interface/AddOns/...`),
  `savedvars/read_tests.rs:141` (got `WTF/Account/X/SavedVariables/ForeverFriends.lua`),
  `savedvars/read_tests.rs:159` (got 2 files, want 1: on a case-insensitive volume `WTF/...` and
  `wtf/...` are one folder), `install/tests.rs:288` (`LeftLinked` instead of `Updated`, see #2),
  `install/tests.rs:297` and `dataaddon_tests.rs:271` (got `Interface`, want `interface`).
  `tests/golden_coreb.rs` never ran on either system, so the brief's "Windows code never ran"
  still holds for the golden vectors, the install states and `dataaddon::write` on Windows. What
  did run and pass on Windows: `junction_left_alone`, the instance lock and stop-file tests, and
  the replaced-while-read test.
- **Confidence:** certain (CI logs).
- **Fix:** have `lookup_ci` return the directory entry's own name: scan `read_dir` for the exact
  name, then for the first ASCII-case-insensitive match, and keep the probe only as a fallback
  when the directory cannot be listed. That makes the contract true everywhere and fixes #2. The
  test at `read_tests.rs:146` (two spellings side by side) can only exist on a case-sensitive
  volume. Skip it at run time when the second `create_dir_all` lands in the first folder.

### 2. macOS: a wrongly cased `ForeverFriends` folder is treated as a link and never installed or removed
- **file:line** `companion-app/core/src/install/mod.rs:75-82` with `platform/mod.rs:32`
  (`case_fold_paths()` is false on macOS) and #1. `addon_dir` returns `.../AddOns/ForeverFriends`
  (the requested spelling). `fs::canonicalize` calls macOS `realpath`, which returns the disk's
  spelling `.../AddOns/foreverfriends`. With `fold_case == false`, `real != want`, so `is_link`
  returns true.
- **Failure:** on a Mac whose AddOns folder holds `foreverfriends/` (or any other casing),
  `install` returns `LeftLinked` on every run, so the addon is never installed or updated. On
  the same input, `remove(..., &["ForeverFriends"])` answers "left alone, it is a link" and
  deletes nothing. The macOS CI run shows exactly this (`install/tests.rs:288`, left:
  `LeftLinked`). Go installs here: `filepath.EvalSymlinks` walks the path lexically and keeps the
  given spelling, so `IsLink` is false (`companion/internal/install/install.go:115-124`). This is
  a regression against the reference. Windows is not affected in production, because the app
  passes `fold_case = true` there; that test failed on Windows only because its helper
  (`install/tests.rs:39-41`) passes `false`.
- **Confidence:** certain on the outcome (CI); the realpath mechanism is likely.
- **Fix:** the `lookup_ci` change in #1. That makes `base` the disk's name, so both canonical
  paths agree. Alternatively, fold in `is_link` whenever the volume folds case.

### 3. The Wine fallback compares a kernel-resolved working folder with an unresolved game folder
- **file:line** `companion-app/core/src/gamefind.rs:196` (and `:108`, `:134`).
  `/proc/<pid>/cwd` is always the resolved path. `game_dir` is used as given, and nothing in
  `running`'s contract (`:176-187`) asks the caller to canonicalize it.
- **Failure:** on a Steam Deck, `~/.steam/steam` is a symlink to `~/.local/share/Steam`.
  Suppose the game folder is stored as
  `/home/deck/.steam/steam/steamapps/compatdata/<id>/pfx/drive_c/Program Files (x86)/World of
  Warcraft/_forever_` and Wine shows a relative argv0 `Wow.exe`, the fixture case rule 3 exists
  for. Then the cwd `/home/deck/.local/share/Steam/...` is not inside `game_dir`, and `running`
  returns false while the game runs. Rule 2 with `Z:\home\deck\.local\share\...` fails the same
  way. Only rule 2 with `C:` survives, because it maps onto `game_dir`'s own prefix. Go's native
  rule has the same blind spot for `exe`, but rule 3 is new here.
- **Confidence:** worth checking. The rules are already marked unverified; this depends on how
  piece 4 stores the folder.
- **Fix:** state in `running`'s doc that `game_dir` must be canonical, or have the caller compare
  against both `game_dir` and `fs::canonicalize(game_dir)`. Add the Deck symlink to the README's
  "Verify on a Steam Deck" list.

**Follow-ups**
- `companion-app/README.md` and the PR body: say that the golden suite and the Windows
  `dataaddon`/install paths have not run on Windows or macOS until #1 is fixed and CI is green.
  Do not count the current green on Linux as covering them.

**What carried it**
The brief's "CI is running on the PR". Reading the check runs through
`gh api repos/.../commits/b84c6d9/check-runs`, and then the job logs, turned a suspicion about
`lookup_ci` on case-insensitive volumes into six exact assertion failures. One of them
(`LeftLinked` on macOS) showed a production defect, not just a test assumption.
