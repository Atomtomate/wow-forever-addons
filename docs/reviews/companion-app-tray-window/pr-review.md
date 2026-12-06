# pr-review: `companion-app/tray-window` (PR #12)

Head `76948e8`, base `origin/main` `f3e863b`, diff `git diff origin/main...76948e8`. One pass
covering correctness and tests, direction, architecture and weight. Fallback run: the fleet has
no `pr-review.md`, so this combines the four reviewer definitions. Read in place. Lint, tests,
goldens and Go were already known green and were not re-run. The window has not been seen rendered.

**Verdict:** nothing blocking. The brief's invariants hold. The loop runs from the core, and
`companion-app/app` copies no sync logic. One lock serves both programs. The window shows no
times, no "last seen" and no counters. Nothing new crosses the wire or is stored. Quit cancels
the loop. Four should-fixes before ready: an `Unusable` dead end in the window, headless wording
that drifted, a stale parked entry in `docs/IDEAS.md`, and a Verify row that cannot pass yet.
Weight is acceptable once scope is counted (see the last section), with about 40 lines to cut.

## Should

### 1. `Stopped::Unusable` drops its reason, and Connect cannot get out of it
- **`companion-app/app/src/sync.rs:90`**: `Unusable(_)` shows the form with `note: None`.
  **`companion-app/core/src/service.rs:188`**: `set_up` returns "already linked" when
  `is_linked && cfg.hub == hub`, and it never checks that the key loads.
- **Failure:** `device.key` is deleted or unreadable on a linked PC (or the lock file errors).
  `run` returns `Unusable` and the window shows a bare form. Connect skips the link, publishes
  `starting`, and 5 s later the form is back with no words. That loops for good, and nothing
  says what to do: the brief's "every failure says what to do next" is broken.
- **Fix:** in `sync.rs`, pass the reason as the note (`Stopped::Unusable(why) =>
  View::form(Some(why), …)`). In `service.rs:188`, add `&& dir.load_key().is_ok()` so a broken
  key links again. Better: move the `Stopped`→`(View, wait)` table at `sync.rs:86-95` into
  `view.rs` as a pure function with a three-case test. It is the only untested state logic in
  the app crate. Confidence: certain from reading; not run.

### 2. Headless wording and order changed for the Deck
- `companion-app/core/src/service.rs:148`: an expired code now says "…Start again for a new
  one." The CLI used to say "Run setup again for a new one." "Start" means nothing in a
  terminal. The test `an_expired_code_exits_2` only greps for "expired", so it stayed green.
- `service.rs:183`: a bad address now reads "The site address is wrong: <e>." (it was `<e>`).
  `service.rs:159-163`: link errors are reworded. These read better; they are changes all the same.
- `service.rs:185-187`: `setup` now installs the addon and saves `game` **before** linking.
  It used to do so after. An expired or refused link (exit 2/1) now leaves the addon installed.
- After a 401 in the middle of a run, headless now prints the `Unlinked` line ("no longer
  linked … Run setup to link it again") in place of "The site no longer knows this PC…".
  Exit codes are unchanged (0/1/2).
- **Fix:** word `SetUpError::Expired` for both programs ("The code expired or was declined. Set
  up again for a new one.") or map it in `headless/src/main.rs:267`. Name the order change and
  the reworded lines in the PR body as deliberate, so the Deck run-through (S1–S6) expects them.

### 3. `docs/IDEAS.md:24` still says the character next to "in game" is **parked**
The PR unparks it through the D8 revision (`docs/DECISIONS.md:361`) but leaves the backlog entry
saying "parked … not knowable while someone plays (D8)". **Fix:** mark the entry taken by the
2026-12-06 D8 revision, with the "last on" limit, or remove it. About 3 lines.

### 4. `companion-app/README.md:114` (Verify row 6) cannot pass until the hub ships `in_game`
`docs/HANDOFF.md` says the hub does not send `in_game` yet; the README's own note (`:121-124`) only
hints at it. So the owner would see the one-list path and log a failure. **Fix:** mark row 6 "after the hub's
`in_game` change", and say in row 5 that until then the list is one plain list with no headings.

## Nits

- `companion-app/app/src/sync.rs:137-143`: `connect` publishes `starting` after `set_up`
  returns. If the loop's 5 s tick lands between `link::wait` saving the link and that publish,
  the list is overwritten with "Getting the list…" until the next sync (60–300 s). Rare.
  Publish `starting` only if `state(&app) != "list"`, or let the loop alone publish after linking.
- `sync.rs:89-90`: `form(&dir)` scans the game candidates on every 5 s tick and the result is
  thrown away unless the state changes. Build it inside the `if` at `:93`.
- The 5 s retry is not polling in the brief's sense. It reads `config.json` and `state.json`
  read-only (`config.rs:251,278`) and never contacts the hub; the hub sees nothing and the window
  shows no time. It is what notices a headless `setup` or a finished Connect. Keep it.
- `docs/CONTRACT.md:291`: "leaves out a `character` that is or has the wrong type" is missing a
  word: "that is **empty** or has the wrong type" (the code filters empty, `wire.rs:257`).
- `companion-app/core/src/config.rs:225`: an empty `LOCALAPPDATA` (or `HOME`) gives the relative
  path `ForeverFriends`, so the key would be written in the working directory. The Go reference
  errors (`companion/internal/platform/platform_windows.go:47-50`). Return `Option<PathBuf>` and
  say so. For the layer rule, this belongs in `core::platform` beside the Go `ConfigDir` it
  mirrors, not as `cfg!` branches in `config.rs`.
- The hostname now lives in two copies: `app/src/platform.rs:27-34` and
  `headless/src/main.rs:143` (Linux only). One `core::platform::host_name()` would serve both
  (−6 lines).
- `ui/main.js:24`: removing the character means *editing* this line, not deleting it, which is
  what A2 asks for. Split it:
  `var said = "in game";` / `if (row.character) { said += ", last on " + row.character; }`.
  The second line is then the one to delete.
- `ui/main.js:85`: the heading "Everyone" lists only those *not* in game. Use "Everyone else"
  under an "In game" heading.
- `ui/main.js:50`: **Choose…** is only offered when no folder was found, so a wrongly found
  folder can only be fixed by typing. Always show it (−1 line).
- `companion-app/app/Cargo.toml:3`: the description still says "tray app skeleton".
- Deck asymmetry: the unit's `Restart=on-failure` (`headless/src/main.rs:469`) means a headless
  `run` that finds the app holding the lock exits 0 and never comes back, while the app takes
  over from headless. The Deck's desktop mode is the only place both can run, so write one line
  in the README rather than code.
- No "restart the game once" after Connect, and no word when the site is unreachable
  (stuck on "Getting the list…"). Both are named as left in `docs/HANDOFF.md`, so they are not
  findings. The first is a small follow-up: `Done.addon` already carries the line.

## Checked and fine

- §5 and secrets: `in_game` is held in memory only (`View`). It is not logged (`Live::log`
  receives only the syncer's lines) and not written. The device name sent at link was already
  sent by headless. No new file in the config folder.
- Quit (`tray.rs:53-56`): `cancel()` then `exit(0)`. `SystemSleeper` and `link::wait` share the
  flag. A request in flight dies with the process. Writes are atomic renames and the lock is
  released at exit. `RunEvent::ExitRequested { code: Some(0) }` is not prevented.
- Lock: taken in `service::run` after the linked check and before the revoked check, as before.
  Headless finding it held prints "already running" and exits 0, unchanged. The app retries
  every 60 s.
- Threads: the view mutex recovers from poison; tray and menu setters are called off the main
  thread, and Tauri 2 sends them to the main thread itself. A double Connect is stopped by the
  disabled button and the `linking` guard.
- Windows paths: typed and picked folders go through `gamefind::normalize(Style::host())`. The
  `default_dir` test compares `Path` components, so `L/ForeverFriends` equals `L\ForeverFriends`.
- Contract: additive. `in_game` sits outside `roster`/`roster_etag`, and a missing field reads as
  "does not say". Both fakes (`hubfake.go:218`, `fake_hub.rs:291`) write it at the same byte
  position, and the goldens regenerated clean. Parsing follows §3.3, tested in
  `wire.rs:365-383`. The first sync after start clears `roster_etag` (`service.rs:255-258`); a
  test covers it and §3.3 now allows it.
- Tests are fast: the core takes 0.47 s and headless 0.43 s, all on fakes. Headless `tests.rs`
  is unchanged and green.

## Weight

+1340/−398 against a plan of about 660 added. Two things make up most of the gap:
1. **Scope.** The plan cut part 3 (setup and linking in the window); the session's brief
   restored it. Part 3 is about 330 lines: `service::set_up` with `SetUp`/`Code`/`Done`/
   `SetUpError`/`link_failed` (about 120), its tests (about 45), `sync::connect` and `form`
   (about 60), the UI form, the picker kept and CSS (about 70), and its README rows (about 35).
2. **Moves.** About 190 of `service.rs`'s 340 non-test lines are the headless `Live`/`run`/
   `install_addons` moved verbatim, which shows as +190 here and −190 in `headless/src/main.rs`.

Net new is therefore about 450 for parts 1–2 plus about 330 for part 3. That is on plan for 1–2.
The code itself is not verbose: there is no wrapper layer, no trait with one implementation,
and the tests are short. Concrete cuts, about 40 lines:

| Where | Cut | Lines |
|---|---|---|
| `app/src/view.rs:36-47` | `#[derive(Default)]` on `View` (`&'static str` defaults to `""`); delete `View::of`'s body and use `View { state: "list", ..Default::default() }` | −10 |
| `core/src/service.rs:111-119` | `SetUp` is three `&str`s used at two call sites: pass them as parameters | −12 |
| `core/src/service.rs:484-489` | `a_code_nobody_approves_expires` repeats `headless` `an_expired_code_exits_2` and `core/tests/link.rs`'s expiry: delete | −6 |
| `core/src/service.rs:288` | write the guard as `if is_linked`-minus-revoked once: a `Config::linked()` used here and in `is_linked:108` | −2 |
| `app/capabilities/default.json:10` | `core:event:allow-unlisten`: the page never unlistens | −1 |
| hostname copies (nit above) | one core function | −6 |
| `companion-app/README.md:117` | row 9 restates §5's file list; the owner learns nothing new from it | −1 |
| `README.md:19-22` | the "in game, last on" rationale repeats the D8 revision: one clause and a pointer | −3 |

Not worth cutting: `Event::Running` (headless needs a print once the lock is held);
`running_by`'s count (headless `status` shows it); the `Rig` in the `service` tests (four tests
share it).
