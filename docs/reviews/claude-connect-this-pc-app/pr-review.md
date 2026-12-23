Reviewed at `0b6a0dd`.

**Verdict:** not ready — when the window is closed and the site is away, the member is not told that the PC is still on their profile, which §3.4 promises; and three of §3.4's checks have no test that fails without them. All nine items are small folds that need no second pass.

**Decisions:**
- No Try again, and a quit before That's me is undone at the next start: recorded in `docs/CONTRACT.md` §3.4, `docs/HANDOFF.md` and the PR body's draft, not in `docs/DECISIONS.md` (item 7).
- That's me switches the autostart on: recorded (§3.4, PR body, for the owner to drop).
- The link type comes from `tauri.conf.json` without the deep-link plugin; the crates `url` (core) and `serde_json` (app): recorded (PR body).
- Check 6 sends the member to the profile on the site; a PC whose answer never came stays there: recorded (§3.4).
- The 429 text and the minutes of a code set up by hand changed as well: recorded (PR body, "Along the way").

**Measured:** 2,028 lines added under `companion-app/` without its README, against 700 planned and 1,080 accepted. Suites at this commit: the app's 9 tests 0.00 s, the core's 158 in 0.25 s, all other suites 0.5 s or less each, `make rstest`'s command 2.4 s without the build; `screens.js` 12.4 s; the new CI step 12 to 19 s. No time budget was stated. "CI" and "Companion app" are green on this commit.

### 1. correctness · medium · `companion-app/app/src/link_in.rs:159` — an Undo by closing the window, with the site away, deletes the files and tells nobody
Proof: §3.4: "Undo (and closing the window) … when the hub does not answer the `unlink`, the app deletes them all the same and says to remove the PC on the member's profile." Real app, hub answering `unlink` with 503, window closed with the X at "Is that you?": key and config gone, no window, nothing said. After Quit and a new start the first screen carries no notice, and the PC is still on the hub. The same when the window is closed while the app connects (`attempt`, line 138). The text sits only in the memory of a window that is gone.
Fix: open the window where that text is set: `window::open_main(app)` in `say`, and after `finished` when a left attempt set it, outside the desk's lock. Tried in a copy for `say`: the window comes back with the text.

### 2. correctness · medium · `companion-app/core/src/connect_tests.rs:415`, `:439`, `companion-app/app/src/desk.rs:96` — three rules of §3.4 have no test that fails when they are broken
Proof: every suite stays green with each of these changes. Check 5: a second link of the same site keeps the old code (the member then sends a dead one). Check 6: `store.reset()` removed in `redeem`, so a removed PC that is linked again stays "revoked" and never syncs. Check 7: Connect no longer clears the pending link by hand. The same three pass at `62b119d`, so the cuts did not lose them; they never existed. The PR body's "Every check and every row … has its case" is not true yet.
Fix: three short cases, about 20 lines, tried in a copy (they pass on this commit and fail on the three changes): after the removed PC's That's me, `service::is_linked` is true; Connect answered with 410 leaves `pending` empty; the desk hands the newest code to `redeem`.

### 3. correctness · low · `companion-app/app/src/link_in.rs:200` — a link that arrives while That's me is saving leaves its question open over a PC that is now linked
Proof: real app with the save slowed by 4 s, a link of another site during it: "Connect this PC to …?" stays up while the app syncs. Check 6: a linked PC "asks nothing". Nothing is sent; Connect answers that the PC is already connected.
Fix: close an open question when `confirm` succeeds, as `hand_done` does (`d.leave(None)` in its last desk call; tried).

### 4. correctness · low · `companion-app/app/src/desk.rs:205` — leaving a running attempt starts a second undo, which can hit the next link
Proof: the left attempt cleans up itself (`link_in.rs:139`), and `leave` starts another thread for the same. If that thread gets the config's lock last, after a new link has reached "Is that you?", it undoes the new one; That's me then says "This PC is no longer connected". Shown with that thread delayed in a copy; 0 of 400 without the delay on Linux, but `std::sync::Mutex` promises no order.
Fix: `held` only for `Step::Mine`, and the assertion at `desk.rs:459` turned round. Tried: a left attempt still ends with no device and no files.

### 5. correctness · low · `companion-app/core/src/connect_tests.rs:276`, `:281` — the test of "nothing before That's me" hangs instead of failing
Proof: with the folder guard at `companion-app/core/src/service.rs:285` removed, the run syncs for ever on the fake clock; the test process never ended and had to be killed. In CI that is a job timeout without a message.
Fix: `rig.sleeper.cancel_at(…)` before the first run too, as the last run has it.

### 6. correctness · low · `.github/workflows/companion-app.yml:177` — "the code is not on the page" also passes when the page could not be read
Proof: `Page` returns an empty string when its node process fails (its errors go to a file), and an empty string does not match the code.
Fix: keep the page's text in a variable and also throw when it lacks `second.example.invalid`.

### 7. direction · low · `docs/DECISIONS.md:343` — the entry says the owner confirmed that the app "is built as §3.4 is written", but two of its rules were changed after that
Proof: the entry is from `1a296cd` (11:48), the two rules went in `4d05d71` (13:11), by the organizing session. That stands only in `docs/HANDOFF.md`, which the next session replaces, and in the PR body.
Fix: one dated sentence under the entry naming the two rules and who decided them.

### 8. direction · low · `docs/IDEAS.md:65`, `docs/HANDOFF.md:182` — the backlog and the plan still list this work as to come
Proof: "next, piece 8 … Needs the hub's side and the CONTRACT §3 change first", and piece 8 carries no status, while finished pieces say "Done in".
Fix: say in both that the app's half is built in PR 25 and the hub's half is open.

### 9. weight · low · PR body, "Size" — no reason for the overrun, and no suite times
Proof: 2,028 lines are 88 % over the accepted 1,080. The body gives the numbers but not why, and has no wall time beside the CI step's 19 s; the ledger's "Scope that grows past the plan" and `.claude/agents/CLAUDE.md`, "Plan before code", ask for both.
Fix: one sentence with the reason, and the times above.

Architecture: no finding.

**Ledger:** `seen Scope that grows past the plan — PR 25's body, "Size"`

**Follow-ups:** `companion-app/README.md:167` (row 9) quotes "…then try again."; the app says "…then press Connect again." It was so on `main` before this change.

**Friction:** checkouts of two commits that share one `CARGO_TARGET_DIR` mix their builds: after my copy of `62b119d` had used `companion-app/target`, the repository's own `cargo test` failed to compile against the older core. I cleaned the three workspace crates there and rebuilt; the suites pass again.

**What carried it:** the brief's "tests that cannot fail": breaking each check on purpose found item 2, and running the app with a hub that answers 503 found item 1.

Not checked: anything on a Windows screen (the browser's prompt, the window coming to the front, focus in WebView2, Defender, the tray's Quit); the order of waiting locks on Windows; the hub's half; macOS; the Go companion or the headless program meeting an unfinished link. My quits called `link_in::quit` directly, not through the tray menu.
