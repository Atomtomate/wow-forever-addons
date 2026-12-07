Reviewed at `19a6eef`.
**Verdict:** not ready. The workflow, the `--latest` handling and the §5 facts hold up, but the PR publishes a release for friends before piece 8 without recording that the owner agreed, which goes against D9 decision 6.
**Decisions:** a public release that reaches friends before the "Connect this PC" link (piece 8): not recorded, see 1. Only `app-v` releases are marked latest, and `v`/`headless-v` publish with `--latest=false`: recorded (`release.yml` header, README, HANDOFF). A full release, not a pre-release: recorded. The first start opens no window, left for a later piece: recorded.
**Measured:** 195 added, 7 removed in 4 files; the PR body states no estimate. No Lua, Go or Rust suite changed. The dispatch run 47788951302 is green on all three jobs. On Windows it built `Forever Friends_0.0.1_x64-setup.exe` (3.00 MiB), which the glob matched, and wrote `<hash> *ForeverFriends-Setup-windows-x64.exe`, a valid `sha256sum -c` line. The publish step only runs on a tag, so it is untested.

### 1. Direction · high · `docs/HANDOFF.md:5` — a release for friends before piece 8, against the owner's D9 decision 6
Proof: `docs/DECISIONS.md:327-329` says the link "lands before the first release that reaches friends. Until then the member (in practice the owner, testing) types or pastes the address". `docs/HANDOFF.md:150` ("the first release that reaches friends waits for piece 8") and `:158` are unchanged. This PR's HANDOFF paragraph, "For testers" (`companion-app/README.md:36`) and the release notes all aim at friends typing the address. No owner quote changes the order.
Fix: record the owner's words that the test round may go ahead before piece 8 (a dated note under D9 or in HANDOFF) and reword `HANDOFF.md:150,158` to match. Otherwise keep the release to the owner until piece 8.

### 2. Correctness · medium · `.github/workflows/release.yml:151` — the friend steps skip a button and the code check
Proof: the template defines `MUI_FINISHPAGE_NOAUTOCLOSE` (`installer.nsi:434`), so after **Install** the progress page stays open until the friend presses **Next**. "Next, Install, wait, Finish" (`release.yml:151`, `companion-app/README.md:45`) leaves that out. The static page order puts the skipped start-menu page between the directory page and the install page (`installer.nsi:414-428`), so the first page's button may also read Next rather than Install; that is unverified. Step 6 (`release.yml:153`, `README.md:48`) never says to open the address the window shows, or to press Link only when the code matches, which the window itself asks (`app/ui/main.js:190`).
Fix: "Next, Install, Next once it says Completed, Finish". Step 6: "open the address the window shows, logged in to the site, and press Link if the code is the same". Row 11 checks the button labels.

### 3. Direction · medium · `companion-app/README.md:184` — row 11 lacks the exact lines to run for the §5 checks
Proof: `agents.local.md` invariant: "written down as ... 'verify on the PC' with the exact line to run". Row 11 gives `certutil` but only "check the folders and registry entries in §5" for the rest, including the two §5 items marked "verify on the PC".
Fix: add the lines, e.g. `reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Run" /v "Forever Friends"`, `reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run" /v "Forever Friends"`, `reg query "HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Forever Friends"`, `dir "%LOCALAPPDATA%\io.github.atomtomate.foreverfriends"`. Run them after the toggle is switched on and again after the uninstall.

### 4. Weight · low · `.github/workflows/release.yml:146-160` — two copies of the friend steps that already differ
Proof: the release notes and README "For testers" (`README.md:36-52`) say the same six steps in different words: only the notes say "check the game folder" and give the Chrome wording. The `--latest` reason is also written three times (`release.yml:5-7`, `README.md:157-160`, HANDOFF). A hub page will make three copies of the steps. The brief asked for both sites, so the owner decides.
Fix: make the README section a link to the release page, or a pointer to `release.yml`'s notes, so the steps live in one place. Keep the `--latest` reason in the workflow header only.

### 5. Direction · low · `docs/CONTRACT.md:451` — the fixed asset name the hub links to is not in the contract
Proof: `CLAUDE.md`: "`docs/CONTRACT.md` is the one home of what the addon, the companion and the hub exchange". The hub hard-codes `releases/latest/download/ForeverFriends-Setup-windows-x64.exe`. Renaming the asset in `release.yml` would break the hub, and nothing in the contract would warn.
Fix: one line in §5, or in a short release subsection, naming the URL as the hub's promise.

**Ledger:** `seen Rule told at several sites — .github/workflows/release.yml:5, companion-app/README.md:157, release.yml:146 vs README.md:36`
