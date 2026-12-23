Reviewed at `a5b0cd1`.

**Verdict:** not ready: the plugin, installer and signing claims hold, but the leaked-key way back cannot run through the release job as designed, a PC that is not linked breaks the promise to the member, and six smaller points would mislead the building. All are sentences in the four documents.

**Decisions:**
- The app runs its own signed installer, which changes D7: recorded (D11).
- Files come from the public GitHub release, so GitHub sees each friend's internet address: recorded (`docs/CONTRACT.md` §5.3).
- Tauri's plugin with `requireSignedVersion`; key in the GitHub environment `release`, one Approve per release; once a day per version: recorded (D11).
- The private key has no password: silent (item 9).
- A member cannot switch updates off: silent; one clause in D11 point 1 would show it to the owner.

**Measured:** 158 lines added, 14 removed, documentation only; D11 is 59 lines. The building is estimated at 450 lines; no time budget for its CI job (item 10). The "28 crates" were recounted from the two `cargo tree` lists: 28. Correctness here means the factual claims and whether the design would work when built.

### 1. correctness · high · `docs/DECISIONS.md:461` — the way back from a leaked key is refused by the release job that point 6 designs
Proof: point 5 says delete the secret, then release a version that carries the new public half and is signed with the old key. Point 6 fails the job when the secret is missing (it was just deleted) or "is not the partner of the public half in the app" (in this release it never is). Tauri only warns there because of rotation (`tauri-cli` `src/bundle.rs:315`).
Fix: in "Leaked": make the new pair, release once with the old key still in the environment, that release's pull request switching the comparison off, and only then replace the secret. Keep the check strict otherwise.

### 2. correctness · high · `docs/DECISIONS.md:425`, `docs/CONTRACT.md:836` — on a PC that is not linked, every update throws the app's window open, possibly over the game
Proof: `companion-app/app/src/link_in.rs:231-237` opens the window at each start while the PC is not linked or has no game folder, and `window.rs` takes the focus; with `/R` alone the new app cannot tell an update from a normal start. Without a saved folder the game is never seen: `core/src/gamefind.rs:153-160` compares with the prefix `\`, which no program path starts with. So "only while the game is not running" is always true there, against "the sign goes away and comes back" and "nothing may nag".
Fix: restart with `/R /ARGS --updated` and let `link_in::start` not open the window for it (`connect::parse` ignores it: not a link); take the folder for the game check from `sync::form(dir).game`, which also looks in the usual places. Say both in D11 point 1 and §5.3.

### 3. correctness · medium · `docs/DECISIONS.md:437` — after a blocked installer the running version goes on without its tray icon
Proof: the plugin calls `on_before_exit` before `ShellExecuteW` (`updater.rs:1017-1048`); its default is `cleanup_before_exit` (`lib.rs:121`), which clears the tray icons (`tauri-2.12.5/src/app.rs:1128`, "always exit immediately after"). If Windows refuses the file, `install` returns an error and the app runs on with no icon; only the Start menu reaches it.
Fix: a fourth trap in `docs/HANDOFF.md`: replace the hook with one that hides the icon (`set_visible(false)`), and show it again when `install` returns an error.

### 4. correctness · medium · `docs/DECISIONS.md:468` — the CI proof stands still at its first case, and its last case can pass without proving anything
Proof: the runner's PC is not linked, so the window opens at every start (item 2; `companion-app.yml` already reads that page) and point 1 then forbids asking. After the real update the restarted app has its window open again, so "the lower one must not be fetched" is true because nothing was asked.
Fix: say that the job closes the window before each case that expects a question, and that "not fetched" means `latest.json` was requested from the runner's server and the installer was not.

### 5. direction · medium · `docs/HANDOFF.md:203` — a date for the owner's sitting tells a public repository when they are at their PC
Proof: the repository is public (`gh api`), the brief allows nothing private about the owner, and no other file on `main` gives such a date.
Fix: delete the date; "once the building is merged" is the condition. It stays in the pushed commit unless the branch is rewritten or squashed.

### 6. correctness · medium · `docs/HANDOFF.md:206-213` — the key steps can save the wrong thing as the secret, and leave the key in the clipboard history
Proof: the key is copied in step 2 and pasted at the end of step 3, after the owner has likely copied `app-v*` and `TAURI_SIGNING_PRIVATE_KEY` from this page; GitHub never shows a secret again, so the mistake appears at the release. "Copy something else" does not remove an entry from Windows' clipboard history (Win+V), which can also sync to other devices.
Fix: do the environment first, up to the filled-in secret name; then copy once and paste twice, into GitHub and into the password manager. End with: Win+V, **Clear all**.

### 7. correctness · medium · `docs/DECISIONS.md:448-451` — three claims hold only under settings the design does not name
Proof: "without a window (`/S`)" needs `plugins.updater.windows.installMode: "quiet"`; the default is `passive`, `/P`, a progress window (`config.rs:21-22`). "28 crates" was counted without the plugin's default feature `zip`, which adds `zip` and `tar` (`Cargo.toml.orig`; neither is in the count). "Until the public half is there, the app does not look" needs `"pubkey": ""`: the field has no default (`config.rs:169`), and without it the plugin fails and the app does not start.
Fix: name the three beside `requireSignedVersion`: `installMode: "quiet"`; `default-features = false` with `rustls-tls` and `system-proxy`; an empty `pubkey` until the key exists.

### 8. correctness · medium · `docs/DECISIONS.md:464` — the split keeps the key from the build only if the signing job takes nothing runnable from it, and the approval needs one rule
Proof: the design does not say where the second job gets Tauri's signer. Copied from `release.yml:76-85` it is the shared cache with `~/.cargo/bin/cargo-tauri.exe`, which the first job can have saved after running every crate's build script and test. And the environment checks only the tag's name: a tag `app-v9` pushed on an unmerged commit brings its own `release.yml`, so Approve is the only guard.
Fix: point 6: the signing job installs the pinned CLI itself, without the cache, and only the signing step sees the secret. Point 5: "approve only when you have just pushed that tag yourself".

### 9. direction · low · `docs/HANDOFF.md:205` — `--ci` makes a key without a password; D11 does not say so, and the tool warns the owner against it
Proof: `tauri-cli` `src/signer/generate.rs:34-38`: "For security reasons, we recommend setting a password instead."
Fix: one clause in D11 point 5: no password, because it would lie beside the key in both places. In step 1: "it warns about the missing password; that is intended".

### 10. weight · low · `docs/HANDOFF.md:196` — the new CI job has no time budget, and its design is made of waits
Proof: today's `installer` job takes 3 min 12 s (run 51395473778), 100 s of it one build. Two more builds and five cases that each wait the minute after a start come to about 8 minutes more on every pull request that touches the app.
Fix: state a budget and make the first wait one of the job's test settings (a few seconds).

### 11. correctness · low · `docs/CONTRACT.md:837`, `docs/HANDOFF.md:222` — two small slips
Proof: the installer "writes what §5.2 lists and nothing else", but it also rewrites the link type's keys of §5.1 (`installer.nsi:716`). U4's `type "%LOCALAPPDATA%\..."` works in a command prompt, not in the PowerShell the steps above use.
Fix: "what §5.1 and §5.2 list"; "in a command prompt" in U4.

**Follow-ups**
- The building also has to change `release.yml:112` ("Windows asks this once per new version"), "Not here yet: updates" in `companion-app/README.md`, and the "nothing else" list in `.claude/agents.local.md`; piece 7 names none of them.
