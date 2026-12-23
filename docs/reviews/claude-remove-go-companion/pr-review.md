Reviewed at `134f2ede`.

**Verdict:** not ready: the removal itself is clean, but the record and the PR body say four things about what goes that are wrong or incomplete (items 1 to 4). All are sentences; no code changes, no second pass needed.

**Decisions:**
- The `v*` release job goes: recorded (D9, decision 4; PR body).
- The app and the addon carry separate version numbers: silent (item 2).
- The golden files can no longer be regenerated: recorded (`companion-app/README.md`, `.claude/agents.local.md`).
- `make check` means `lint test`: recorded (PR body).

**Measured:** 139 lines added, 8,250 removed, as the body says; no estimate was given to me. `make lint test` 0.4 s (103), core and headless tests 6.3 s with a warm build, 216 passed. At the time of reading CI was green except `installer`, still running.

### 1. direction · medium · `docs/HANDOFF.md:7` — "the `v*` release job ... never ran" is false, and the PR body says the same
Proof: the job `release` succeeded in both runs of `release.yml`, started by hand: run 47657902741 (2026-12-06) and run 47788951302 (2026-12-07). Each still holds its artifact `companion` with the four Go builds. What is true: no tag ever started it and nothing was published.
Fix: "never published anything" in `docs/HANDOFF.md`; in the body, "it only ever ran by hand and published nothing" in place of "it never ran".

### 2. direction · medium · `README.md:57` — the rewritten release section settles a point D9 lists as open, and D9 still cites this section for the old rule
Proof: `docs/DECISIONS.md:379`: "the Go companion and the addon share one number ... (`README.md`, "Releasing the companion"); whether the app keeps that rule is for piece 5." The section now gives the companion the number in `companion-app/Cargo.toml` and the addon its own `## Version`. The release jobs already worked that way; no decision says so.
Fix: one dated line at that open point, and one line in the body so that the owner sees it.

### 3. direction · medium · PR body, "one check no longer runs in CI" — a second one goes: the only test of `tools/parse_sv.py`
Proof: `companion/internal/savedvars/savedvars_test.go:86` (`TestParseAgreesWithPythonLive`, base commit) ran the script on a sample and compared the JSON. Nothing else in the repository tests it; `README.md:68` and `tools/pull_sv.ps1:28` depend on it. The script still gives the expected JSON on that sample today (run by hand).
Fix: name it in that paragraph. The same paragraph says the Go job was "the only one that installed `lua5.1`": the `lua` job does too (`.github/workflows/ci.yml:17`); the Go job was the only one that ran the companion's tests with it.

### 4. direction · medium · PR body, "What only it could do" — `status` on Windows is missing from the list
Proof: Go's `status` said whether the game is seen as running, how many characters the addon's file holds and which file cannot be used. The headless program has it, but no Windows release (the body says so for `remove`). The app's Settings show only "Linked to the site", the start switch and the version (`companion-app/app/ui/main.js:324`); a file problem is only in `companion.log`, and whether the game is seen only on the site, or in the list once the hub sends `in_game`.
Fix: one bullet in the body.

### 5. correctness · low · PR body, "leave such a folder alone and say so" — they also refuse to connect the PC until the folder is gone
Proof: headless `setup` with a `ForeverFriends` folder holding one text file: "The addon could not be installed in ...: the ForeverFriends folder exists and is not this addon", exit 1, the site never asked. The app uses the same `service::set_up`, and **That's me** stops the same way (`companion-app/core/src/connect.rs:373`). Go linked the PC on a "no". Once linked, only the log says it (`service.rs`, `run`).
Fix: say it in the bullet: "stop there; rename or delete the folder first".

### 6. direction · low · `companion-app/README.md:40` — the list of what uninstalling leaves is not complete, here and in the body
Proof: `docs/CONTRACT.md` §5.2: `%APPDATA%\` and `%LOCALAPPDATA%\io.github.atomtomate.foreverfriends` go "only with "Delete the application data" (unticked)". Step 16 of this README's own uninstall sheet says it too.
Fix: add "and, unless you tick "Delete the application data", the app's two data folders (`docs/CONTRACT.md` §5.2)".

### 7. direction · low · `companion-app/README.md:171` — two more checks of the Go list are in no list of the app, though the body reads as if five were all
Proof: Go's item 4, the game is seen when it was started as administrator; and item 7, an older download leaves a newer addon alone. The word "administrator" appears in this README only for the key file. No test can prove the first (`companion-app/core/src/platform/windows.rs:31`), so `CLAUDE.md` wants it written down.
Fix: two lines in "Also open, for the same PC".

### 8. direction · low · `.claude/agents.local.md:106` — "CI is `.github/workflows/ci.yml`" now names a workflow that checks only Lua
Proof: `ci.yml` has one job, `lua`; the companion's checks are in `companion-app.yml`. Line 90 still lets the companion keep a "program copy"; only the Go program copied itself.
Fix: name both workflows; drop "program copy" for the installer's folder of §5.2.

### 9. direction · low · `companion-app/README.md:91` — the module table lost the sentence that limited it and now reads as all of `core/`
Proof: "Ported from the Go program ... (piece 3, "core port B")" is gone. The table lists 10 of the 21 modules in `core/src/lib.rs`; `hub`, `wire`, `config`, `link`, `key` and `transport` are not among them.
Fix: one sentence under the table: the others are described at the top of their own files.

### 10. correctness · low · `companion-app/core/src/hub.rs:12`, `companion-app/core/src/link.rs:7` — the reason for the differences from the contract is gone, and "never edit" a vector blocks one way of settling them
Proof: "that follow Go" was the only reason in the code; it is left only in `docs/HANDOFF.md:233`, a file the next session replaces. `golden/link/device_names.json` pins one of them ("  pc  " is kept untrimmed). If the owner moves the code to the contract, that test fails and `companion-app/README.md:110` forbids the fix.
Fix: "that the golden vectors keep" in the two comments where it holds; in the README, "change one only together with `docs/CONTRACT.md`".

### 11. correctness · low · `companion-app/core/src/gamefind.rs:4` — `first` is not pinned by any golden vector
Proof: `core/tests/golden_coreb/gamefind.rs` has two tests, `normalize` and `running`; `first` is only in a unit test (`gamefind.rs:247`). The old sentence claimed it too.
Fix: drop `first` from the sentence.

**Follow-ups:**
- Code only the Go program's behaviour needed: `request_stop`, `stop_requested` and `clear_stop` (`companion-app/core/src/instance.rs:71`) have no caller outside tests, and `install`'s `confirm` with `Action::LeftForeign` has none either (`service.rs:86` passes `None`). About 60 lines with their tests, and "and the stop-request file" in the README table. Not here: this pull request changes only comments in Rust.
- `lua5.1` for the Linux job of `companion-app.yml` stands only in the PR body, which nobody reads after the merge. One line in `docs/HANDOFF.md` keeps it.
