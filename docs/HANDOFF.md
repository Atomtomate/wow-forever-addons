# Handoff — 2026-12-24 (the addon list per member, built; the order of the PC steps), over the self-update of 2026-12-23 and what came before

Read this after `CLAUDE.md`. Replace it when the next session closes.

**Last (2026-12-24, `claude/addon-list-build`): the addon list, the app's and the addon's half**
(`docs/DECISIONS.md` D13, decided; `docs/CONTRACT.md` §3.5). The site's half is in the hub's `main`.
Run together in the cloud; not run in the game. The owner decided the same day that it is in
`app-v0.0.1`: its checks on the PC are in step 3 below, before the tag.

**Before it (2026-12-24, `claude/addon-list-design`): the design of the list** (D13, §3.5).

**The owner's next steps, in this order.** 1 and 2 need no update of the site,
only the site running; any Windows PC with the game will do.

1. **The app, linked by hand**, with the installer from **Run workflow** on "Release" (at the bottom of
   the run's page, under Artifacts): rows 1 to 5, 7, 8 and 10 of "Verify on the PC" in
   `companion-app/README.md`, then L1 to L6 of "Verify the look on the
   PC" (L6 before L5: row 10 unlinked the PC, and L6 links it again). Row 9 is not in this round.
2. **The key**: the four steps under piece 7 below. A session puts the public line into
   `companion-app/app/tauri.conf.json` by a small pull request.
3. **After the site's update:**
   - Row 6 of "Verify on the PC" ("In game"), then C1 to C13 of "Verify Connect this PC on
     the PC", both in `companion-app/README.md`.
   - The addon list, with a new installer from **Run workflow** on "Release" that has it: rows 9 and 10
     of "Verify in client" in `addons/ForeverFriends/README.md` (the lines for the game), then row 12
     of "Verify on the PC".
   - The tag waits until "What it sends" on the site's Companion page names the list from 0.0.1; the
     hub's page said 0.0.2 on 2026-12-24 (corrected there, not here). No announcement on Home.
   - The tag, never over GitHub's Releases page (that would break the hub's Download):
     `git fetch origin; git tag app-v0.0.1 origin/main; git push origin app-v0.0.1`. Then on GitHub:
     Actions, the run, **Review deployments**, **Approve**. Then row 11 of "Verify on the PC".
   - The download address on the site's Admin page (`docs/CONTRACT.md` §6).
4. Rows U1 to U4 with `app-v0.0.2`.

**Before it (2026-12-23, `claude/self-update`): the app updates itself on Windows** (D11,
`docs/CONTRACT.md` §5.3): `app/src/update.rs`, the job `update` in `companion-app.yml`, which proves
it with throwaway keys, and the job `publish` in `release.yml`, which signs. Until the owner's key
is in the app it asks nobody, and a tag `app-v*` fails. The design was pull request 28.
**Before it (2026-12-23, `claude/remove-go-companion`, PR #27): the Go companion is gone** (D9,
decision 4): `companion/`, `go.mod`, `embed.go`, its CI job and the `v*` release job, which built
nothing else and never published anything. The golden files stay, frozen. What is left of its README's list for
the PC is at the end of "Verify on the PC" in `companion-app/README.md`. Below, "Go" is history.

**Before it (2026-12-23, `claude/connect-this-pc-app`, PR #25): the app's half of "Connect this
PC".** `docs/CONTRACT.md` §3.4 and §5.1 are built in `companion-app/`: the link type (by the
installer, from `tauri.conf.json`, no plugin), the reading of the link and the redemption
(`core/src/connect.rs`), which question is open and what a second link may do (`app/src/desk.rs`),
the glue (`app/src/link_in.rs`) and the page. While no site is linked the window opens by itself.
§3.4 gained a sentence wherever it was silent, and two of its rules went to keep the code small (the
organizing session, 2026-12-23): there is no Try again (the member presses the button on the site
once more), and quitting before That's me undoes nothing at once, the next start does. The first one
changes the hub's half: no answer to a second redemption with the same key. After the joint run of
both halves (47 runs, the same day) six places that told the member the wrong thing were put right,
and the hub took a rule of its own: a member has one PC per name (§3.1).

- **The owner:** the sheet "Verify Connect this PC on the PC" (C1 to C13) in
  `companion-app/README.md`, once the hub has its button. CI starts the installed app by a link and
  sends it a second one; nobody has yet seen, on a Windows screen, the browser's prompt, the window
  coming to the front, the one-second rule, or Defender when That's me switches the autostart on.
- **Decided by the owner (2026-12-23):** That's me keeps switching "Start with Windows" on, as
  §3.4 says.
- **For the owner to see, decided by the organizing session (2026-12-23):** when the site says that
  this PC was removed, the app switches "Start with Windows" off, also for a PC set up by hand;
  the next That's me switches it on again.
- **Next:** the organizing session runs both halves (the hub's `claude/connect-this-pc`) against
  each other once more, with the six fixes, before the merge.
- **Still so:** the window has no way to cancel a link set up by hand while it waits for the code
  (a link from the site does end it). A PC is removed on the member's profile; the app has no
  button for it, on purpose.

**Also 2026-12-23 (`claude/verify-race-skill-ids`): §4's tables checked against Blizzard's data,
no code.** The Battle.net Game Data API (`static-forever-eu`) and the client's UI source confirm
the nine profession skill ids, the nine class tokens and the eight race tokens. The Skyborne
token is `Skyborne`, one for both races (ids 95 and 96), so the token alone maps to neither of
the hub's two Skyborne races. The detail and the sources: `docs/CONTRACT.md` §4.
**Then `claude/race-id`, the same day:** an entry carries `race_id`, `UnitRace`'s third return,
from the addon through both companions (`docs/CONTRACT.md` §1, §3.3, §4). The hub's half (the id
decides, else the token) is a session of its own there; until it is deployed the hub ignores the
field. It must be in the first release friends install.
Left for the game: items 2 and 4 of "Verify in client" in `addons/ForeverFriends/README.md`
(`UnitRace` on a Skyborne of each kind; whether a profession's rank sits on the table's id or
on a tier's).
**Then `claude/contract-section-4`, the same day, no code:** a run of the real hub against the
real companion on 2026-12-23 changed three rules of `docs/CONTRACT.md` §4: when a skill
list replaces the professions, matching a character typed with its surname, and when the
profile's main role is cleared. The hub's half is `claude/first-sync-fixes` in `Atomtomate/wow-forever-hub`.

**Also 2026-12-07 (`claude/app-release`):** tag `app-v<version>` publishes the Windows installer
at §6's address (`release.yml`, job `app`). The installer starts the app when done (Tauri's
default). What the install keeps: `docs/CONTRACT.md` §5.2. The owner's steps are at
the top of this file.

**Before it (2026-12-07, `claude/connect-link-contract`): piece 8's contract, no code.** The
owner wants friends to test with one click and chose the link first (D9, decision 6, dated
line). The design is `docs/CONTRACT.md` §3.4, §5.1 and §6, all additive. The friend's flow it
serves: log in, Companion page, **Download**, run the installer past SmartScreen, **Connect this
PC**, confirm in the app, "Is that you?", restart the game once.

The hub's half is a session of its own in `Atomtomate/wow-forever-hub` (branch
`claude/connect-this-pc`), against the "Checklist for the hub" at the end of §3.4.

**Then (2026-12-06, `companion-app/look`):** the window and the tray got one look, "the tavern"
(`companion-app/README.md`, "The look"), a new mark the owner chose (a tavern sign with an
infinity on the tankard), icons from two SVGs (`companion-app/ASSETS.md`),
tabs once linked (Friends, Settings) and the autostart switch in Settings, shared with the tray
menu. Pictures of every state: `docs/screenshots/companion-app/`. **Verify:** the owner runs
"Verify the look on the PC" (L1 to L7) in `companion-app/README.md`; nothing has been seen on a
real Windows display. The next view (own characters, addons, updates) is one more tab.

**This session (`claude/wizardly-rubin-duvk3b`):** the findings of the owner's first run of the
headless program on Windows.

- **Fixed:** a settings file that exists and cannot be read is no longer reported as "not linked"
  (`service::run` returns `Unusable` with the reason; the app shows it as the setup form's note);
  headless `run` names the settings folder when not linked; headless `setup` suggests
  `service install` only on Linux, `run` elsewhere. The settings folder (`%LOCALAPPDATA%\ForeverFriends`)
  and the PC's name (`COMPUTERNAME`) were already right since #12.
- **`status` exit 255, not reproduced:** the code returns 0 and `headless/tests/exit_codes.rs` now
  starts the built program and checks the exit codes of `status` (also with a game folder, which
  lists processes) and `run` on all three systems in CI. If the owner still sees 255 with a build of
  this branch, the next step is the shell: try `cmd /c "forever-friends-headless.exe status & echo %errorlevel%"`
  and, in PowerShell, `.\forever-friends-headless.exe status; $LASTEXITCODE`.
- **The two `http_loopback` tests on the owner's Windows PC:** the likely cause was the test
  server's 2-second read timeout. On Windows a receive that times out leaves the socket unusable
  and closing it can reset a connection the client still reads, dropping the unread part of the
  4 MiB answer ("Peer disconnected"); CI's runners are fast enough never to hit it. The server now
  waits up to 60 s (past the client's 5 s), and the assertions print what came back. **Verify on the
  PC:** `cd companion-app` then `cargo test -p forever-friends-core --test http_loopback`.
- Measured by the owner in the client, not built on: no file names the current character before
  logout; `WTF\Config.wtf` gets `lastCharacterIndex` 15–25 s after entering the world, an index into
  `WTF\Account\<acc>\character-list-order.txt` by id, not name.

**Signing settled for now (2026-12-06, D9 decision 1):** Windows builds ship unsigned; no certificate
is being obtained and nothing about signing blocks piece 5. The hub's install page should carry
screenshots of the two warnings (the browser's, "Windows protected your PC") and the click path
(More info, Run anyway). Self-update (piece 7) is what keeps later versions warning-free. Open: a
no-cost route to signing, to be looked for later; and Smart App Control, which blocks an unsigned
installer outright, so revisit if it blocks a friend.

**Addon realm fix (2026-12-06, `addon/forever-realm`):** the first real-client run showed
`GetRealmName()` is `""` on Forever and the realm is `UnitName`'s second return; the addon recorded
nothing. Fixed (`docs/CONTRACT.md` §1, `docs/RESEARCH.md` §8). Owner tries `/reload`, `/ff status`,
`/dump ForeverFriendsDB.characters`. Left: MarketScan still reads `GetRealmName()`.

The tray window session's record, still current:

**This session (`companion-app/tray-window`):** the owner asked for "a small gui up and running
soon that shows who is online with which character". The window now lists who is in game, with
setup and linking inside it, on the core's one `service::run` that the headless program also
calls. Piece 4 below is done by it except the §5 lines noted there.

- **Contract (additive):** the sync answer may carry `in_game` (`docs/CONTRACT.md` §3.3), and §5
  names the tray app's config folder and the one-loop-per-PC lock. **The hub does not send
  `in_game` yet**: its side is a change in `Atomtomate/wow-forever-hub`, and until then the window
  shows one plain list (the older-hub path). D8 has a dated revision (wording to confirm with the
  owner): the character may be shown, worded "in game, last on <character>".
- **The open question, answered from the repository:** nothing the client writes at login names
  the character being played. SavedVariables are written only at logout and `/reload`
  (`docs/CONTRACT.md` §1; `docs/RESEARCH.md` §1), and the addon's `login` log line reaches disk
  with them. So the hub can only know the most recently recorded character, newest `seen`, and
  the window says "last on". A `/reload` after logging in makes it the current one. Removing the
  character from the window is one line in `companion-app/app/ui/main.js`.
- **Verify on the PC:** the owner runs the new five-minute list in `companion-app/README.md`
  (its "Verify on the PC", ten rows) on Windows, from the installer artifact of the pull
  request's CI run. Nothing in the window has been seen on a real display.
- **Left:** the hub sends `in_game` (hub repository); after setup the window does not repeat
  "restart the game once" (the line is in headless `setup` only); the window cannot cancel a link
  in progress; no word in the window when the site is unreachable (it keeps the last list, or
  "Getting the list from the site..." at first); autostart is still the skeleton's toggle;
  `docs/CONTRACT.md` §5 still owes the installer folder, the autostart entry, the app's data
  folder and the web view's cache before any release to members.
- **Deck asymmetry, noted not coded:** the unit has `Restart=on-failure`, and a headless `run` that finds
  the app holding the lock exits 0 and is not restarted, while the app takes over from headless.
  Only Desktop Mode can have both.
- Earlier, unchanged: the headless program is in the pull request from `companion-app/headless-deck`.
  Before anyone relies on it on the Deck: the owner pushes `headless-v0.0.1` after the merge, runs
  "On a Steam Deck" and "Verify on a Steam Deck" in `companion-app/README.md` (S1 to S6 and the
  four unverified points), and a session corrects `gamefind`'s constants from the results. The
  open points for the owner listed under piece 9 below stand.

## The companion app: the plan of pieces (2026-11-14)

The owner decided that the companion becomes a desktop app in Rust and Tauri 2, tray-first,
with the Go program kept as the reference implementation until the app reached parity
(`docs/DECISIONS.md` D9, which also lists the decisions still open). The research is
`docs/RESEARCH.md`, "Companion app: choosing the technology". The coordinator session cut the
work into the pieces below, one session and one pull request each. **This is the plan, not
decided scope**: the owner can reorder or cut it.

0. **This record** (D9, the research, the backlog, this plan). Documentation only.
1. **App skeleton** in `companion-app/`, run in parallel with piece 0; touches only
   `companion-app/`, the `Makefile` and `.github/workflows/`. Tauri 2, tray-first, a window
   only on demand, an autostart toggle, single instance, a folder picker, a
   notification, an original placeholder icon, a per-user Windows installer, CI on Windows,
   macOS and Linux, and a "Verify on the PC" sheet the owner runs to see the unsigned install
   and the native feel. It adds the `make` targets a Rust change must pass and names them in its
   pull request; writing them into `CLAUDE.md` and `.claude/agents.local.md` was done by
   piece 2 (core port A).
   It is a skeleton for the owner's PC, not a release to members, so it may install and
   register autostart ahead of the §5 change that piece 4 or 5 makes. No URL scheme: it
   arrives with piece 8 (D9, decision 6).
2. **Core port A**, in parallel with piece 3: a Rust library crate with no Tauri dependency:
   the wire formats, request signing, the hub client, config, atomic file writes, the log, the
   link flow and a fake hub for tests, proven byte-for-byte against the Go program with golden
   files generated from it.
3. **Core port B**, in parallel with piece 2: reading SavedVariables, finding the game folder,
   the embedded addon and its installation, the member list file, the instance and the
   platform. The sync loop and telling that the game runs moved to piece 9.
4. **First-run setup and linking** in the app's window; status in the tray. *Done in the tray-window pull request (2026-12-06), except the §5 lines below.* It or piece 5
   changes `docs/CONTRACT.md` §5 to name the installer folder, the autostart entry, the app's data
   folder and the web view's cache (proposed in the body of the piece 0 pull request), before
   any release to members. Here the member types or pastes the hub's address; piece 8 adds the
   link.
5. **Windows release**: the installer, autostart, the release workflow rebuilt for builds per
   operating system, Windows builds unsigned (D9, decision 1, 2026-12-06); the Go companion removed (D9,
   decision 4; done 2026-12-23). It builds and signs the
   release; **the first release that reaches friends waits for piece 8**.
6. **macOS and Linux** (the `docs/IDEAS.md` entry that was next after version one).
7. **Updates** (`docs/DECISIONS.md` D11, `docs/CONTRACT.md` §5.3): built 2026-12-23; the key is
   still to be made. **Order:** before the tag `app-v0.0.1`.
   The app's requests to the hub trust the webpki CA roots of its build and use rustls's `ring`
   provider, which upstream has deprecated in favour of `aws-lc-rs`; updates refresh both. The
   updater itself trusts Windows' certificates, so an app with aged roots can still update.
   - **The owner, one sitting at the PC**:
     1. No Rust needed. Download `cargo-tauri-x86_64-pc-windows-msvc.zip` from Tauri's own release
        `tauri-cli-v2.12.4` (https://github.com/tauri-apps/tauri/releases/tag/tauri-cli-v2.12.4),
        extract it, open PowerShell in that folder and run
        `.\cargo-tauri.exe signer generate --ci -w "$HOME\ff-update.key"`. It prints two paths, not
        the key, and warns that there is no password: that is intended (D11). The same command was run
        with that release's Linux build and a throwaway key; the Windows file has not been run.
     2. On GitHub, this repository, Settings, Environments, New environment, `release`: tick
        **Required reviewers**, add yourself and press **Save protection rules**; under **Deployment branches and tags** choose
        selected ones and add the **tag** rule `app-v*`; **Add environment secret**, name
        `TAURI_SIGNING_PRIVATE_KEY`, and leave its value empty for the moment.
        After step 3 reload the page: your name and the rule `app-v*` must still be there, or a tag
        would be published without asking you.
     3. `Get-Content "$HOME\ff-update.key" -Raw | Set-Clipboard`, then paste twice: as that value
        (save), and into a new entry of the password manager. That is the backup.
     4. `Get-Content "$HOME\ff-update.key.pub" -Raw | Set-Clipboard`, then paste to the session, which
        puts it into the app. This line is public and about 150 characters long; the private one
        begins the same but is more than twice as long: never send that. Then `Remove-Item "$HOME\ff-update.key"`, press Win+V and
        **Clear all** (if Windows offers to switch the history on, there is none).
     After that, each release is the tag and one **Approve** on GitHub (the phone will do), only
     for a tag you have just asked for.
8. **"Connect this PC" link** (D9, decision 6). The app's half is done in pull request 25; the
   hub's half is open. **Order:** after piece 4 and before the first release to friends; it
   is numbered 8 only so that references to the other pieces stay valid.
9. **Headless program and Deck service** (D10). **Order:** right after the first Windows
   release (D12). A small headless program on the core: the sync loop, a command line with `setup`,
   `run`, `status` and `remove`, the `systemctl --user` unit, and a diagnostic that prints what
   the program sees of the game process and folders on a Deck. It also takes "telling that the
   game runs" from piece 3. What is unverified on the Deck (game detection under Proton,
   a user service in Game Mode and across a SteamOS update, the Proton prefix path) is written
   into a "Verify on the Deck" sheet. How the companion and the addon reach the Deck is the
   installer app's job (another session); the seam is open. The sync loop includes the outage
   report (D7, job 5), which piece 2 left to it.

   Piece 9 leaves these **open for the owner**:
   - the `docs/CONTRACT.md` §5 change for the Deck: the user-service unit file and the
     program copy;
   - whether "the first release waits for piece 8" applies to that friend's Deck;
   - who builds the Linux release;
   - "autostart only once linked" (`docs/CONTRACT.md` §3.1 step 4, near line 181), now for the
     unit;
   - which D7 job the service is.

   Cancellation: the core cancels only the poll sleep, not an in-flight HTTP call, so
   `systemctl stop` can wait up to one transport timeout.

**D12 (2026-12-23): the first release goes to the friends on Windows, the Steam Deck comes right
after it.** This replaces the order in D10.

Still to be done as its own small piece (the coordinator's brief of 2026-12-06, given on the
owner's go-ahead; not an owner quote): splitting `docs/DECISIONS.md` into one file per decision
under `docs/decisions/`, as `docs/TOOLING.md` describes ("one file per decision, front matter",
layout and schema in its Job 2 section, to be built after pull request #5 has merged).

Discord is backlog, not part of the first release.

What this changes in the list below: the tag `v0.1.0` is never pushed and the Go companion's
"Verify on the PC" run is not done (D9, decision 4, the owner: "yes"); the first release is the
Tauri app, and the "Verify on the PC" run is piece 1's sheet. Everything about the addon and the
hub stands. Still open in D9: the licence file (deferred), macOS notarization, and the open points
for the pieces.

## What piece 2 found: where the Go reference and the contract disagree (2026-12-06)

The Rust port follows Go in all four. `docs/CONTRACT.md` is unchanged; the owner decides, for
each, whether the contract or the code moves. `contract:` notes sit at the places in the Rust
code (`hub.rs`, `link.rs`).

- **`X-FF-Seq` is not capped.** §3.2 (the header table) says at most 15 digits; the client
  does not cap it.
- **Adopting a 409's sequence number can move it backwards.** §3.2 says the companion
  continues from the returned number plus one; Go does that even when the returned number is
  lower than its own.
- **Link polling (`wait`) stops on 413 as well as 400.** §3.1 step 4 says every answer other
  than 200, 400 and 401 is asked again at the same interval, which includes 413; the §3.3 table
  treats 413 as 400 for a sync.
- **The device name is trimmed only when cut, and counted in code points.** §3.1 step 2 says
  `device_name` is cut to 40 characters; it does not say whether the result is trimmed.

## State on 2026-11-13, still current

- **The order changed.** PR #1 (MarketScan) is merged on the owner's word; it has not run in the
  game. The owner then made the first addon the group installs **ForeverFriends**, the link
  between the game and the hub: members, their characters, online status (D6 to D8). Three
  programs build against one file, `docs/CONTRACT.md`.
- **Merged on 2026-11-13, on the owner's word, all six:**

  | Pull request | What | Review pass |
  |---|---|---|
  | #3 `lane/foreverfriends` | D6 to D8, `docs/CONTRACT.md`, the addon (96 specs) | four reviewers, folded |
  | #4 `lane/companion`, stacked on #3 | the companion, Go (13 packages), release workflow | four reviewers, folded |
  | #2 `tooling/agent-fleet` | the agent fleet as a submodule, the overlay, friction notes | not run: docs and tooling |
  | `Atomtomate/wow-forever-hub#12` | the hub's side: linking, signed sync, "in game" (290 tests) | five reports, folded |
  | `Atomtomate/wow-forever-hub#11` | the fleet mounted in the hub | not run |
  | `Atomtomate/agents#28` | an overlay skeleton and notes from this session | not run |

  The reports are under `docs/reviews/<branch>/`; each pull request's body says what was folded
  and what was declined, with the reason.
- **Proved here:** an end-to-end run in the cloud container with the real hub on loopback, the
  real companion binary and the real addon in the simulated client. Link through the hub's
  approval form; upload; a character without a skill list keeps the professions typed on the
  site; an older file changes nothing; the member list is written, loaded by `lua5.1` and
  answered from by `/ff`; a display name built to break out of the Lua file stays a string;
  Remove on the profile makes the next sync "unlinked". CI runs the Go tests on Ubuntu and on
  Windows; the Windows runner found one real parser defect (CRLF), fixed.
- **Not proved anywhere:** anything in the real game, and anything on a real PC. Two lists say
  exactly what to check: "Verify in client" in `addons/ForeverFriends/README.md` (8 items) and
  "Verify on the PC" in `companion-app/README.md`.

### What has to happen before anyone can use it

Since D9 (2026-11-14), item 2 is dropped: v0.1.0 is never tagged, and members get the Tauri app
(decision 4). Item 1 stands for whatever companion links first.

1. The hub on the server is updated to `main` by the owner's ops session, so that a companion
   has something to link to. `PUBLIC_URL` must be `https://` and `TRUST_PROXY=1` behind Caddy.
   Until then the companion stops with `could not reach the site (status 404)`.
2. The owner pushes the tag `v0.1.0` (it must be `v` plus the `## Version` line of
   `addons/ForeverFriends/ForeverFriends.toc`). The release workflow, which has never run,
   builds the files the hub's `/companion` page links to.

### First steps for the next session

These were written before D9. The tag and the Go companion's "Verify on the PC" run in steps 1
and 2 are replaced by the plan at the top; the addon's "Verify in client" list, steps 3 to 5 and
the hub update still stand.

1. Ask the owner whether the ops session has updated the hub and whether the tag `v0.1.0` is
   pushed; look at the release workflow's first run.
2. With the owner at the PC, after the release: the companion's "Verify on the PC" list first
   (SmartScreen and Defender on an unsigned program that copies itself and adds a Run key is
   item 12: the owner sees it before any friend does), then the addon's "Verify in client" list.
   Record what the client and the PC actually did in `docs/RESEARCH.md` as a dated "Observed"
   section, and change `CLAUDE.md`'s facts if the client disagreed.
3. From that run, fix the tables in `docs/CONTRACT.md` §4 and the hub's `src/companion.js` if
   the game disagrees. Since 2026-12-23 both are checked against Blizzard's data (the note at the
   top): the skill ids are confirmed, the Skyborne token is `Skyborne` for both races. What the
   run still has to show is items 2 and 4 of the addon's "Verify in client".
4. Then the next work, in the order D13 proposes: **the addon list per member**, then **macOS and
   Linux** (the group has Mac and Linux players; in version one they link and upload but never show as
   in game). The Steam Deck (piece 9) comes right after the first Windows release (D12); macOS and the
   Linux desktop stay in piece 6.
5. MarketScan's own "Verify in client" list is still open.

### Decided by the owner on 2026-11-13

In D6 to D8 with their words: ForeverFriends first; a companion per member, written in Go, one
executable that carries and installs the addon and checks that the hub is reachable; the addon
list right after version one; a PC is linked by browser approval and signs every request (no
pasted token); the hub keeps the game's time of a character's last read and never shows it; the
group has Mac and Linux players.

### How the 2026-11-13 session ran, for the next one

- **Two corrections from the owner at the close; both are rules in `CLAUDE.md` now.** The
  finished pull requests had all been left as drafts, so nothing told the owner what to review.
  And one session ran every lane and every review in a single context that grew from 90,000 to
  900,000 tokens: of the 150 million tokens it read, 89% were read above 400,000. One session
  now carries one pull request, and `.claude/settings.json` caps a context at 400,000. For
  several pieces, open one session per piece (a cloud session can open them itself).
- The owner's agent fleet did the work: `impl-director` cut the plan, the direction and
  architecture reviewers read the plans before code, three specialists built in three
  worktrees, four reviewers read each pull request. `.claude/agents.local.md` (pull request #2)
  holds this repository's answers to the fleet.
- A cloud session that starts outside a checkout does not list the fleet's agents; they run
  through the fleet manual's fallback. Add `Atomtomate/agents` to the session's repositories.
- **The pass for three pull requests used up the owner's five-hour limit once.** Two runs died
  mid-work and were resumed from where they stopped once the limit reset. Resume an agent
  (a few thousand tokens) instead of starting a new one (150k or more). The numbers are in
  `Atomtomate/agents#28`.
- busted in a fresh cloud container: `luarocks install busted` cannot fetch two of its
  dependencies there (GitHub source archives). What worked: a three-line stand-in
  `/usr/local/share/lua/5.1/term.lua` returning `{ isatty = function() return false end }`, and
  `mediator.lua` (one pure-Lua file) fetched from `raw.githubusercontent.com/Olivine-Labs/mediator_lua/v1.1.2-0/src/mediator.lua`
  into the same folder. CI no longer has the problem: it installs from Ubuntu packages.
- The end-to-end run was a throwaway script outside the repository (it needs both
  repositories checked out). Keeping one under `tools/` is worth a thought; it found nothing
  the reviews did not, but it is the only thing that runs all three programs together.
