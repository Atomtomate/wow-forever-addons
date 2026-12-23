Reviewed at `22ccee4`.

**Verdict:** not ready: I found no way to install something unsigned or older, no restart loop and no way for another job to read the key, but the release job accepts a damaged public key that installed apps would refuse for ever, the owner's key steps can hand out the private key or leave the approval off, and no test notices when the check for the running game is wrong. All nine are small folds.

**Decisions:**
- What D11 decided is built as written: when it asks, once a day per version, `requireSignedVersion`, the key only in the job `publish`: recorded.
- The first wait can be shortened by `FF_UPDATE_FIRST_WAIT`, also in a member's app, never lengthened: named only in the code now (the plan that said so left `docs/HANDOFF.md` with this change); harmless.
- Windows before the Steam Deck (D12): in the later local commit `8a134c9`, documents only, read but not part of this verdict.

**Measured:** 515 lines added beside `Cargo.lock` (508 without the fleet commit) against about 480: 6 % over. The app's 16 tests 0.03 s, the whole `cargo test` 4.2 s without the build. CI job `update` 7 min 31 s against at most 8, its test step 2 min 21 s; green on this commit.

### 1. correctness · medium · `.github/workflows/release.yml:138` — the job publishes although the public key in the app is damaged, and then no installed app can ever update
Proof: it compares only the key's id, 8 of 42 bytes. I ran the step's own lines with the pinned CLI and a throwaway key: one wrong character late in `pubkey`, one changed key byte, and a line end after the key all "go on to publish"; minisign-verify 0.3.2, called as the plugin calls it, refuses all three. The CI job `update` puts its own key in, so nothing tests the real line, which a session copies by hand. Repair: every member installs by hand.
Fix: verify the signature with the app's key instead of comparing ids, about as many lines: `openssl pkeyutl -verify -rawin` over `openssl dgst -blake2b512 -binary` of the installer, the key being the last 32 bytes behind the DER head `302a300506032b6570032100`, the signature the last 64 bytes of its second line. Tried: right key passes, wrong character and changed byte fail (the line end still passes).

### 2. correctness · medium · `docs/HANDOFF.md:213` — step 4 has the owner send "this line" while the private key is still in the clipboard
Proof: step 3 puts the private key there; step 4 only prints the public one, so it must be selected and copied by hand. If that copy fails, the paste sends the private key to the session, which writes it into a public pull request. It does not look wrong: both files are one base64 line and start with the same 25 characters (compared; 348 against 152 long).
Fix: `Get-Content "$HOME\ff-update.key.pub" -Raw | Set-Clipboard`, then paste it to the session: "about 150 characters; the private one is more than twice as long".

### 3. correctness · medium · `companion-app/app/src/update.rs:89` — nothing fails when the check for the running game is wrong
Proof: with `!game.is_empty()` turned into `game.is_empty()`, so that a game in a known folder is never seen, all 16 tests pass and clippy is clean; the CI job has no game either. The app would then restart during play, which D11 promises first. The test at line 170 only checks that `free` is an "and" of three values.
Fix: one CI case before c (not tried): a folder `World of Warcraft\_forever_\Interface` under `%ProgramFiles(x86)%`, a copy of `ping.exe` running from `_forever_`, the app started with `--updated`: nothing asked after 15 s. Then write `free` into `is_free` and drop its test (11 lines).

### 4. correctness · medium · `docs/HANDOFF.md:207` — step 2 never says to save the approval rule, nor to look whether it holds
Proof: the step ticks **Required reviewers** and goes on. As I know GitHub's page, that part has a button of its own, **Save protection rules**; its documentation is blocked from here, so this is from memory. Not saved, a pushed `app-v*` tag signs and publishes without asking, and D11 point 5 rests on that question.
Fix: "press **Save protection rules**; when all is entered, reload the page: your name and the tag rule `app-v*` must still be there".

### 5. correctness · low · `.github/workflows/companion-app.yml:328` — cases e and f do not show that the program running afterwards is 0.0.2
Proof: `Installed` reads `DisplayVersion`, which the installer writes (`installer.nsi:748`) whatever became of the program file (`:693`; a silent NSIS installer skips a file it cannot replace). Case f is green with a 0.0.1 program too: 0.0.1 is not higher than 0.0.1.
Fix: in e also `(Get-Item $exe).VersionInfo.ProductVersion -eq '0.0.2'` (tauri-build writes it from the same version).

### 6. correctness · low · `.github/workflows/companion-app.yml:298` — cases a and b stay green if the shortened wait stops working
Proof: they look for 20 and 15 s; with the normal minute nothing is asked in that time by any app. c to f would not notice, `Until` waits 90 s. Today it works: d, e and f took 11 to 12 s each in this run.
Fix: let `Until` take a limit and give d 30 s.

### 7. correctness · low · `.github/workflows/release.yml:114` — "Run workflow" does publish when a tag is chosen in its list
Proof: the condition asks for `ref_type == 'tag'`, which is also true for a manual run on a tag; the file's head and `companion-app/README.md:150` say a manual run never publishes. It still needs the approval. `headless` (`:52`, older) has the same gap without one. On a branch it is right: `publish` was skipped in run 51416499359.
Fix: add `github.event_name == 'push' &&` in both places, and turn `:47` round to match.

### 8. direction · low · `docs/HANDOFF.md:15` — step 3 names the tag but not how to make it
Proof: no document has the command. The way GitHub's page offers, "Draft a new release", publishes a release without the installer as Latest: the hub's Download answers 404 (`docs/CONTRACT.md` §6) and `gh release create` then stops because the release exists.
Fix: `git fetch origin; git tag app-v0.0.1 origin/main; git push origin app-v0.0.1` (works in PowerShell 5.1), "not over the Releases page", and where Approve is: Actions, the run, **Review deployments**.

### 9. weight · low · PR body — no measured numbers, and "has not run yet" is no longer true
Proof: the manual asks for lines against the estimate and suite times; the body has neither.
Fix: the line "Measured" above.

Architecture: no finding. Locks are taken in the order `link_in.rs` names, and the main thread never waits for the config's lock.

**Follow-ups**
- `companion-app/README.md:138` says "the app itself never uses the network"; that was wrong before this change (it syncs) and is more so now.
- After `8a134c9`: `companion-app/README.md:353` still calls the Deck "the first user", and `docs/HANDOFF.md:231` still lists what follows from doing it first.
- Row U1: first drag the icon out of the **^** menu and see whether it is still outside afterwards. tray-icon's source says Windows may forget that when the program is replaced.

**What carried it:** the brief's "could it be green for another reason?": it led to items 3, 5 and 6.

Not checked: anything on a Windows PC (the installer's behaviour is read from its template and seen only through CI's log); GitHub's pages for environments and approval; the commit of `download-artifact` (that of `checkout` is the one CI resolved for v4); the job `publish` as a whole; an installer that Defender or Smart App Control stops.
