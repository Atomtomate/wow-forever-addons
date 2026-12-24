# Forever Friends companion app

A tray-first desktop app in Rust and Tauri 2. It links a PC to the site, keeps the addon and the
member list in the game folder, sends the characters, and shows in a small window who is in game.
No hub address is in this repository: the site's link carries it, or the member types it.

## What it does today

- Lives in the tray (notification area). Closing its window does not quit it; **Quit** in the
  tray menu does. The menu's first line, and the icon's tooltip, say "2 in game", "Nobody in
  game" or "Forever Friends" when that is not known. Left click on the icon opens the window
  (not on Linux, which sends no click events: use the menu).
- **First start:** as long as no site is linked the window opens by itself and says to press
  **Connect this PC** on the site. That button opens a `foreverfriends://` link; the app shows the
  site's address and asks, links the PC on **Connect**, asks "Is that you?" with the member's name,
  and only on **That's me** installs the addon, starts syncing and switches on starting with the
  computer. It then says to restart the game once. **Undo** or closing the window takes the link
  back; after a quit the next start does. The rules are `docs/CONTRACT.md` §3.4; what the installer
  registers is §5.1.
- **Set up by hand**, a small button below, is the old way: the site's address and the game folder
  (found in the usual place on Windows, with a **Browse...** button to pick it), then **Connect**: it
  shows a code and the site's page (with **Copy**) where a logged-in member presses Link.
- **Afterwards:** the background loop of the core (`service::run`, the same function the
  headless program runs) syncs, and the window lists who is in game first ("In game · last on
  <character>", the D8 revision's wording), then everyone with their main. The characters go up
  with this PC's addon list (`docs/CONTRACT.md` §3.5). An older
  hub that does not say who is in game gets one plain list. No times are shown. Once linked,
  the window has two tabs, **Friends** and **Settings** (this PC's link, and the same start
  with the computer switch as the tray menu).
- **One loop per PC:** whichever program holds `run.lock` in the config folder syncs. If the
  headless program already runs, the window says so and takes over a minute after it stops.
  The config folder is the headless program's (`docs/CONTRACT.md` §5); `FF_CONFIG_DIR` overrides it.
- Optional **start with the computer** toggle in the tray menu and in Settings (off until That's me
  or the member switches it on). A second start brings the first one's window forward. On the very first start one notification says
  "Forever Friends is in your tray" (a marker file `first-start-done` in the app's data folder).
- macOS: tray only, no dock icon; the game's process cannot be listed there, so it syncs at the
  idle pace and never shows anyone in game from this PC.

**Updates (Windows):** the app updates itself while nobody uses it: the icon goes away for a few
seconds and comes back, no window opens, and if it fails the running version goes on. When it asks,
and whom, is `docs/CONTRACT.md` §5.3; the last answer is in `update.json` in the config folder. While
`pubkey` in `app/tauri.conf.json` is empty it asks nobody.

Not here yet: code signing, an installer and the `foreverfriends://` link for macOS and
Linux (the Steam Deck uses the headless program, D10). To unlink this PC, remove it on your
profile on the site. Uninstalling leaves the two addon folders in `Interface\AddOns` and the settings in
`%LOCALAPPDATA%\ForeverFriends` (the key is there): delete them by hand (what else stays: `docs/CONTRACT.md` §5.2). The characters stay on
the site until you delete them on your profile.

## For testers

Download <https://github.com/Atomtomate/wow-forever-addons/releases/latest/download/ForeverFriends-Setup-windows-x64.exe>;
the latest release's notes (written in the `publish` job of `.github/workflows/release.yml`) walk
through the warnings and the setup.

## The look

**Direction: "the tavern".** A calm, friendly small program with a fantasy-inn feel, not a gamer
overlay or a raid tool: paper and ink neutrals (warm off-white in light, warm near-black in dark,
following the system), aged gold as the
one identity colour (buttons, the selected tab), green only for someone in game. The system's
font (Segoe UI Variable on Windows), 14 px body on a 4 px spacing grid, 10 px rounded cards with
hairline borders. The mark is a tavern sign with a tankard engraved with an infinity sign (chosen by the owner
2026-12-06); pictures are that sign and a moon over an empty bench, nothing
from the game. Carry it on; do not add a second style.

- **Structure.** Before the PC is linked the window is the setup flow alone. Afterwards a bar of
  tabs (`.bar`, `.tab`) switches views; a new view is one more tab button, one `<section
  class="view">` and a branch in `select` in `ui/main.js`.
- **Vocabulary** (`ui/style.css`, all of it): `.label` section heading (with `.count`), `.card`
  holding `.row`s (`.title`, `.sub`, `.clip`), `.avatar` / `.badge` round marks, `.state` a
  centred picture with a few words (empty, not set up, elsewhere), `.alert`, `.field`, `.button`
  (and `.quiet`), `.switch`, `.wait` with `.spinner`, `.skeleton` rows while loading. Colours are
  the custom properties at the top; dark mode redefines the same names. Icons are `<symbol>`s in
  `ui/index.html` (20 px grid, the text colour), made with `symbol()` in `ui/main.js`.
- **Native habits** kept: no text selection except values, no right-click menu, no reload, find
  or print keys, a visible focus ring for the keyboard only, arrow keys move between tabs, motion
  off when Windows asks for less, Windows high-contrast colours let through.
- **Pictures of every state**, light and dark, are in `docs/screenshots/companion-app/`;
  `node app/tools/screens.js` redraws them from `ui/` with a fake bridge and made-up friends (Inter
  stands in for Segoe UI there). `node app/tools/icons.js` redraws every icon file from the two
  SVGs. Both need Playwright's Chromium and run by hand, never in a build. Where each asset comes
  from: `ASSETS.md`.

## Layout

`core/` is `forever-friends-core`: logic with no Tauri or GUI dependency, tested alone.
`headless/` is `forever-friends-headless`, the companion without a window for the Steam Deck
(below). `app/` is `forever-friends`, the thin Tauri shell (`src/`, the plain HTML page in `ui/`, `capabilities/`,
`tauri.conf.json`, `icons/`: see `ASSETS.md`). The app's own operating-system differences are
functions in `app/src/platform.rs`; the core's (process list, case rules, install candidates) are
in `core/src/platform/`. Dependencies follow the rule in the root `CLAUDE.md`; the app uses `tauri`,
four first-party plugins, `serde` and `serde_json` (named by what Tauri's macro writes for the
`plugins` block of `tauri.conf.json`). That block is only the installer's note of the link type: no
deep-link plugin is loaded, `app/src/link_in.rs` reads the link from the program's arguments.

## What `core/` holds so far

| Module | What it does |
|---|---|
| `savedvars` | Parses and reads the addon's SavedVariables Lua; never runs it. |
| `dataaddon` | Writes the member-list addon (`ForeverFriendsData`). |
| `install` | Installs, repairs or removes the ForeverFriends addon; the addon's `.toc` and `.lua` files are compiled in by `core/build.rs`. |
| `gamefind` | Finds the game folder; decides from process facts whether the game runs, natively or under Wine/Proton. |
| `platform` | The process list (`/proc`, toolhelp, or none), case folding, Windows install candidates. |
| `instance` | One companion per user (a lock). |
| `pathx` | Path styles, and case-insensitive resolution of a game folder on a case-sensitive disk. |
| `syncer` | The background loop: when to sync, the outage report, what each answer does (piece 9). |
| `connect` | The site's `foreverfriends://` link (`docs/CONTRACT.md` §3.4): reads it, sends its code, undoes or confirms. The window's half, which question is open and what a second link may do, is `app/src/desk.rs`. |
| `service` | `run` (lock, addon, loop, what the hub said) and `set_up` (check, install, link): the one copy both programs call. |

The other modules are described at the top of their own files.

Things to know:

- **Golden vectors**, in `core/tests/golden/` and `core/tests/golden-coreb/`, are frozen fixtures:
  the companion's first version, a Go program removed on 2026-12-23, wrote them, and nothing
  regenerates them (their `_about` lines name a generator that is gone), so change one
  only together with `docs/CONTRACT.md`.
- **Case and process rules** are explained in the module docs of `pathx` and `gamefind`. The
  Wine and Proton rules are expected, not yet observed on a device: see the Steam Deck section.
  No test reads the real process list or home folder; the `/proc` reader takes a root and the
  tests give it a fake tree.
- The savedvars, dataaddon and install modules use the core's own `wire` and `atomic_file`.

## Build and test

Rust 1.90 or newer. On Linux, first install the packages listed as `LINUX_GUI_PACKAGES` in
`.github/workflows/companion-app.yml`.

From the repository root: `make rslint rstest` (format, clippy, tests; not part of `make check`).
The core crate alone needs no libraries: `cargo test -p forever-friends-core` in `companion-app/`.
The core's real HTTPS transport is the default `http` feature; `--no-default-features` builds
without it. Run it: `cargo run -p forever-friends`. Plain `cargo build` needs no Tauri CLI.

### Getting the Windows installer

The installer is unsigned and per-user. The installer fetches Microsoft's WebView2 runtime only
if the PC lacks it (Windows 11 and current Windows 10 have it); the app itself talks to
the site and, for updates, to GitHub.

- **Before the pull request is merged:** open the pull request on GitHub, then **Checks**, then
  the run named "Companion app", and scroll to **Artifacts** on its Summary page. Download
  `forever-friends-windows-installer`. You must be signed in to GitHub. It arrives as a `.zip`
  holding the `.exe`.
- **After the merge:** Actions, "Companion app", **Run workflow**, then the same Artifacts
  section of that run.
- Locally: `cargo install tauri-cli --version 2.12.4 --locked`, then `cargo tauri build --bundles
  nsis` in `companion-app/app`.
- **A release (the owner):** raise `[workspace.package] version` in `Cargo.toml`, merge, then push
  the tag `app-v<version>` and approve the job `publish` on GitHub (D11). **Run workflow** on
  "Release" builds it without publishing.

## Verify on the PC

Five minutes, on Windows, the owner. Nothing here is claimed to work until a result is written
in. Install first (see "Getting the Windows installer"); have the site's address (its
`/companion` page shows it) and a login on the site. Right-hand column: what you should see.
The site's own button has its sheet below, "Verify Connect this PC on the PC"; rows 2 to 4 and 9
here are the way by hand.

| # | Do this | You should see |
|---|---------|----------------|
| 1 | Start Forever Friends from the Start menu. Close the window; find the tray icon (under the ^ if hidden), left-click it. | The window opens by itself, and again from the icon: "Welcome to Forever Friends", "Go back to the site and press Connect this PC." and a small **Set up by hand**. |
| 2 | Press **Set up by hand**; look at the game folder field. | Two fields and **Connect**. The `...\World of Warcraft\_forever_` folder filled in if the game is in the usual place; otherwise the field is empty; **Browse...** is always there, and picking the `_forever_` folder fills it. |
| 3 | Type or paste the site's address, press **Connect**. | "Connecting to the site...", then "Approve this PC on the site" with the address (and **Copy**) and a large code like `ABCD-EFGH`. |
| 4 | In a browser where you are logged in to the site, open that address and press Link. | Within a few seconds the window turns into the list, with the tabs **Friends** and **Settings** on top, and "Restart the game once." above it until you press **OK**. |
| 5 | Read the list. | Every member with "Main: <name>". Until the hub sends `in_game` this is one plain list with no headings. |
| 6 | **After the hub's `in_game` change:** start the game, wait about a minute. | An "In game" heading appears, with "Everyone else" below it, and your name moves to "In game" as "In game · last on <character>" with a green dot (the character you last logged out or `/reload`ed on). The tray tooltip and the first line of the tray menu say "1 in game". |
| 7 | Look in `<game folder>\Interface\AddOns`. Restart the game once. | The folders `ForeverFriends` and `ForeverFriendsData`; the game lists the addon. |
| 8 | Quit from the tray menu, start the app again. | The list comes back with no setup. |
| 9 | Failure wording: on a fresh config folder (rename `%LOCALAPPDATA%\ForeverFriends`), try `https://nowhere.invalid`, then a wrong game folder. | "Could not reach the site (...). Check the address and the internet connection, then press Connect again." and "That is not the game's _forever_ folder (it holds Interface and WTF)."; the fields keep what you typed. |
| 10 | On the site, remove this PC from your profile; wait up to five minutes. | "This PC is no longer linked to the site. Connect it again." on the first screen. |
| 11 | The published installer, signed out of GitHub, in Edge: follow the release notes; afterwards check `docs/CONTRACT.md` §5.2 with `dir` and `reg query`, before and after uninstalling. | The warnings and buttons as the notes name them; **Run Forever Friends** ticked; the tray note after Finish. Write down each §5.2 line that differs. |
| 12 | Before the tag, with an installer that has the addon list (**Run workflow** on "Release") and the site updated: restart the game, play, log out, wait a minute, open **Members** on the site and click **Addons** under your name. | The same list as the game's own addon list with **All** chosen in its menu and the groups closed, without Forever Friends' two folders: readable names (no colour codes), versions, "off" behind one switched off for all characters. |

The update, once `app-v0.0.1` is installed and `app-v0.0.2` is published. CI installs one with a
throwaway key from its own machine; it cannot show GitHub's real address, what Defender, SmartScreen
or Smart App Control say to a file the app downloaded, or what the screen looks like meanwhile.

| # | Do this | You should see |
|---|---------|----------------|
| U1 | Leave the app in the tray with the game closed, its window too. Wait up to six hours, or two minutes after starting it again (close its window if one opens). | The icon goes and comes back; Settings in the app shows 0.0.2. No window at all: write down every one, Defender's included. If you had dragged the icon out of the **^** menu: is it still outside? |
| U2 | The same with the game running, then close the game. | Nothing until the game is closed; then as in U1. |
| U3 | Before U1, switch **Start with Windows** on (or off) and delete the desktop shortcut; look again afterwards. | Both are as you left them. |
| U4 | In a command prompt: `type "%LOCALAPPDATA%\ForeverFriends\update.json"`. | When it last asked, the answer in words, and `tried_version` 0.0.2 with its time. |

Write down anything that differs, with the exact words on screen. Not checked by anyone yet: the
window on a real display (the build starts under a virtual display only), the dialog, the tray
tooltip on Windows, and what the hub's `in_game` really carries: the hub's side is its own
change (`docs/CONTRACT.md` §3.3 is the agreed shape).

Also open, for the same PC:

- `icacls "%LOCALAPPDATA%\ForeverFriends\device.key"` lists only this user, SYSTEM and
  Administrators.
- A checkout linked with `tools\link.ps1 ForeverFriends` is left alone: `git status` there shows
  nothing after the app has started.
- The game's own `ForeverFriends.lua` is read: your characters are on the site, and
  `%LOCALAPPDATA%\ForeverFriends\companion.log` names no problem with the file.
- After a change to the member list on the site and a `/reload`, `/ff members` shows it.
- The game is seen as running also when it was started as administrator.
- After the PC slept and woke with the network down, the log shows no outage report.

## Verify Connect this PC on the PC

Ten minutes and one wait, on Windows, the owner, once the site has its **Connect this PC** button. CI proves
that the installer writes and removes the link type and that a link starts the installed app and
reaches a running one; the page's rules are checked in Chromium on Linux. The rest only a Windows
screen can show, and none of it has been seen yet. To start
over at any point: remove this PC on your profile, quit the app, rename `%LOCALAPPDATA%\ForeverFriends`.
The site takes five connects from one address in 15 minutes, and the sheet has six or seven: when
the app says "Too many tries from this network", wait a quarter of an hour and press again.

| # | Do this | You should see |
|---|---------|----------------|
| C1 | After installing, in a command prompt: `reg query HKCU\Software\Classes\foreverfriends /s`. | Four values; the command is `"...\Forever Friends\forever-friends.exe" "%1"`. |
| C2 | Press **Finish** in the installer with **Run Forever Friends** ticked. | The window opens by itself: "Go back to the site and press Connect this PC." |
| C3 | Close the window (the app stays in the tray). In **Edge**, on the site's Companion page, press **Connect this PC**. | The browser asks whether to open Forever Friends (write down its words and buttons). After you allow it the app's window comes to the **front** with "Connect this PC to `https://...`?" and the site's whole address. |
| C4 | Look at the question, touch nothing. | **Connect** is grey for one second, then usable. The keyboard is on **Cancel** (press Tab once and back to see the ring). |
| C5 | Press Enter. Then get the question again from the site and press Escape; again, and close the window with the X; again, press Tab to reach **Connect** and press Enter there. | The first three cancel. Enter on **Connect** does nothing. After each, your profile on the site shows no new PC. |
| C6 | With the question open and **Connect** usable, click into another window, then click straight on **Connect** without a pause. | That click does not connect: the second starts again when the window gets the focus back. |
| C7 | Quit the app from the tray, then press **Connect this PC** in **Chrome**. | Chrome asks in its own words; the app starts and shows the question. |
| C8 | Press **Connect**. At "Is that you?" press nothing yet: look at Task Manager, Startup apps, and at `Interface\AddOns` in the game folder. | "Connected to `https://...` as **<your name>**. Is that you?" No startup entry for Forever Friends, no new folders. |
| C9 | Press **Undo**. Repeat C7 and C8 and close the window there. Repeat once more, Quit from the tray there and start the app again. | Each time this PC is gone from your profile within a few seconds (after the quit: once the app has started again), and the app starts over with "Go back to the site...". |
| C10 | Connect once more and press **That's me**. | The list, and above it "Restart the game once. Forever Friends now starts with the computer; “Start with Windows” in Settings turns that off." **Settings** shows the switch on. **Did Defender say anything at that moment?** (Exact words.) Sign out and in: the tray icon is back. |
| C11 | Press **Connect this PC** on the site again. | "This PC is already connected to `https://...` as <your name>. To connect it to another account, remove this PC on <your name>'s profile first." and no question. |
| C12 | Remove this PC on your profile and press **Connect this PC** at once, then once more. At "Is that you?" press the site's button again, from the browser. Then switch the network off and press **Undo**; the network on again; **Connect this PC**, **Connect**, **That's me**. | The first press says "already connected" for a moment, then the window says "This PC is no longer linked to the site. Connect it again." and nothing above it; Task Manager, Startup apps: off or gone. The second press asks as on a fresh PC. The button pressed at "Is that you?" brings that window to the front. After Undo: "The site could not be asked to forget this PC: remove it on your profile there."; the last connect takes that sentence away and your profile lists this PC once. |
| C13 | Optional, no game in the usual place (rename the game folder): connect, **That's me**. | The window asks only for the game folder; after **Continue** the list comes. |

When the site links this PC and its answer never reaches the app (the app quit first, or the network
went), the PC is on your profile and the app does not know it. Press **Connect this PC** again: the
site keeps one PC per name for each member, so the new link replaces it.

## Verify the look on the PC

Five minutes, on Windows, the owner, on the installer from this pull request's CI run. Nothing
here has been seen on a real display: the pictures are Chromium on Linux.

| # | Do this | You should see |
|---|---------|----------------|
| L1 | Find the tray icon at 100 % scale with the taskbar dark (Settings, Personalization, Colors, "Choose your mode": Dark), then Light. | A round wooden sign with a gold rim and a foaming tankard (the infinity on it shows from 125 %), sharp and readable on both taskbars; not a blurry scaled-down picture. |
| L2 | Open the window in light mode, then switch Windows to dark mode with it open. | Warm off-white with aged-gold **Connect** / tabs in light; warm near-black with lighter gold in dark; it follows the switch at once (close and reopen if not, and write that down). Text in Segoe UI. |
| L3 | Display scale 125 %, 150 %, 200 % (Settings, System, Display); look at the window, the tray icon and the taskbar or Alt+Tab icon each time. | Everything sharp, nothing cut off or overlapping; the window grows with the scale. Resize the window by its edge: the list scrolls, nothing breaks. (Set the scale back.) |
| L4 | Keyboard only: press Tab through the form under **Set up by hand** (or, once linked, the tabs), then the arrow keys on a tab. | A clear ring on the focused thing only; the arrow keys move between **Friends** and **Settings**; Enter in a field presses **Connect**. No ring after a mouse click. |
| L5 | Once linked: **Settings**, flip "Start with Windows"; then open the tray menu. | The menu's check mark matches the switch. Flip it in the menu, open **Settings** again: the switch matches. |
| L6 | Linking: press **Copy** next to the address, paste into the browser. | "Copied" for a moment; the address pastes whole. |
| L7 | Optional: Settings, Accessibility, Contrast themes, pick one; look at the window. | System colours, every control still visible. (Set it back.) |

Write down anything that looks off, with a phone photo if it is easier than words.

## Verify the installer and the native feel on the PC (the skeleton's longer sheet)

For the owner, on Windows, once. Nothing below is claimed to work until a result is written in.
Plain words are fine in the right-hand column: a word, a number, or the exact text on screen
(a phone photo of a warning is good). The installer is **unsigned**, so the warnings are the
baseline to record; signing is a later piece. A later session copies the results into
`docs/RESEARCH.md` as a dated "Observed" section. The `foreverfriends://` link has its own sheet,
"Verify Connect this PC on the PC".

**Where to run it:** a normal PC you use, not a virtual machine. To open a folder path below,
paste it into the address bar of File Explorer and press Enter.

### Before you start

| # | Do this | Write down |
|---|---------|------------|
| A | Today's date. Settings, System, About: Windows edition and version. | Date, edition, version/build: |
| B | Open Edge and Chrome, then each one's menu, Help (or Settings), About. | Edge version, Chrome version: |
| C | Settings, System, Display: the scale (100 %, 125 %, ...). | Scale: |
| D | Settings, Apps, Installed apps: is there an entry "Microsoft Edge WebView2 Runtime"? (If not, the installer will download it from Microsoft, the one time it uses the network.) | Present before installing? Yes / no: |
| 0 | Settings, Privacy & security, Windows Security, App & browser control, Smart App Control. **Do not change it for this test.** | State (On / Evaluation / Off): |

If Smart App Control is **On**, it will probably stop the unsigned installer outright: write down
the message word for word, and stop. The remaining steps need a PC where it is Off or
Evaluation.

### The installer

| # | Do this | Write down |
|---|---------|------------|
| 1 | Download the installer (see above) in **Edge**. It is a `.zip` from a signed-in GitHub page, not what friends will get later, so browsers may warn differently. Does the browser warn? Then right-click the zip, **Extract all** (Windows' own; other tools may drop the "from the internet" mark). Repeat the download in **Chrome**. | Edge said / Chrome said (exact words and buttons). Did Defender say anything? |
| 2 | Run the installer. A blue SmartScreen window may appear. | Its title, whether it says "Unknown publisher" or a name, which buttons it offers (for example "More info", then "Run anyway"): |
| 3 | Watch the installer itself. Afterwards look in the Start menu. | Language and wording; a "Forever Friends" entry? Did Defender say anything? |
| 4 | Later, run the workflow again to get a second build that differs slightly, download it and run it on top. | Do the SmartScreen or browser warnings come back, or look different? |

### Using the app

| # | Do this | Write down |
|---|---------|------------|
| 5 | First start: do you get one notification, "Forever Friends is in your tray"? Then Quit (tray menu) and start again. | Shown the first time? Sender name and icon on it? Not shown the second time? Did Defender say anything at first start? |
| 6 | Find the tray icon (it may be under the ^ arrow); try dragging it next to the clock. Right-click it. | Shown or hidden under ^? Does the menu look like other tray menus (font, dark mode)? |
| 7 | Left-click the icon to open the window. Put it beside Windows Settings. Do this in light mode, then dark mode (Settings, Personalization, Colors). | Do font, size and colours look like they belong next to Settings? Light: / Dark: |
| 8 | In the setup window, press **Set up by hand**, then "Browse...". | Is it the normal Windows folder window? Is the choice shown afterwards? |
| 9 | Try web-page habits in the window: drag to select text; press F5 or Ctrl+R; Ctrl and +; press Tab and look at the focus outline; right-click. | Which of these behave like a web page (selection of labels, reload, zoom, outline, right-click menu): |
| 10 | Set the display scale to 125 %, then 150 % (Settings, System, Display) and look at the window and tray icon. | Sharp or blurry at each? (Set it back afterwards.) |
| 11 | Task Manager, **Processes** tab, expand the "Forever Friends" group (it lists only its own processes). Memory with no window open; with the window open; 30 seconds after closing the window. | Three numbers. After 30 seconds, are the "WebView2" processes gone? Yes / no: |
| 12 | Time from clicking the tray icon to a visible window: the first time, then the second time. Was there a white flash? | Seconds (two values), flash yes / no: |
| 13 | Tray menu: switch "Start with Windows" on (Defender may speak up; row C10 is the same check when **That's me** switches it on). Sign out and in. | Did Defender say anything? Is the tray icon back without you starting it? |
| 14 | Start the app a second time from the Start menu while it runs. | Does the first window come forward, with no second tray icon? |

### Uninstalling

| # | Do this | Write down |
|---|---------|------------|
| 15 | Make sure "Start with Windows" is **on** again. Quit nothing: leave the app running. Uninstall from Settings, Apps. | Did the uninstaller close the running app, or ask you to? |
| 16 | Look at what is left. Task Manager, Startup apps: is a "Forever Friends" entry still listed? Then open each of these in File Explorer: `%LOCALAPPDATA%\Forever Friends` (the install folder), `%LOCALAPPDATA%\io.github.atomtomate.foreverfriends` (the web view's data), `%APPDATA%\io.github.atomtomate.foreverfriends` (holds `first-start-done`). Also the Start menu. | For each: still there? (Note: the uninstaller removes the two data folders only if you tick its "delete application data" box; say whether you ticked it.) |

## On a Steam Deck

`forever-friends-headless` does the companion's jobs with no window, as a `systemctl --user`
service, because Game Mode has no tray and no desktop autostart (D10). The owner sets it up once,
in Desktop Mode, in Konsole (or over `ssh`); the friend then just plays.

```sh
mkdir -p ~/.local/bin && cd ~/.local/bin
base=https://github.com/Atomtomate/wow-forever-addons/releases/download/headless-v0.0.1
curl -LO $base/forever-friends-headless-linux-x86_64 -LO $base/forever-friends-headless-linux-x86_64.sha256
sha256sum -c forever-friends-headless-linux-x86_64.sha256
mv forever-friends-headless-linux-x86_64 forever-friends-headless && chmod +x forever-friends-headless
./forever-friends-headless setup --hub https://<the site> --game "<the _forever_ folder>"   # press Link on the site
./forever-friends-headless service install
./forever-friends-headless status
```

The `_forever_` folder is usually under
`~/.local/share/Steam/steamapps/compatdata/<number>/pfx/drive_c/Program Files (x86)/World of Warcraft/`
(S3 below finds it). The binary is static (musl): it needs nothing from SteamOS.

| Command | What it does |
|---|---|
| `setup` | Links the PC (prints the code and the address to approve it at, then waits) and installs the addon. Without a dialogue: `--hub URL` or `FF_HUB`, `--game DIR` or `FF_GAME`, optionally `--name NAME` or `FF_NAME` (default: the hostname). Whatever is missing is asked on the terminal; with no terminal it stops and names the flag. Exit 0 linked, 1 failed, 2 the code expired or was declined. Run again, it keeps the link and updates the addon. |
| `run` | The loop the service runs: installs or updates the carried addon, then syncs (characters on change, "game running" every minute, the member list, outages). Log: `~/.config/forever-friends/companion.log`. |
| `status` | What it sees, in plain lines: link, last answer from the site, the game folder and how its folders are spelled, the addon's version, the SavedVariables files and their age, whether the game runs and by which rule, the service. **The one command to run when something looks wrong.** |
| `service install` / `service remove` | Writes, enables and starts (or stops and deletes) `~/.config/systemd/user/forever-friends.service`. Only once linked. No `sudo`. |
| `remove [--yes]` | Unlinks the PC, removes the service, both addon folders and the settings; leaves the program file. |

Every command takes `--config-dir DIR` (`FF_CONFIG_DIR`). An installer runs `setup` with the
flags, then `service install`.

Expected, **not yet observed on a Deck** (check with `status`, and the table below):

- That the game is seen as running under Proton (S1, S1b). If not, `status` says
  "Game running: no" and everything else still works: the friend just never shows as in game.
- That a user service runs while the Deck is in Game Mode: from another PC, `ssh` in during
  play and run `status` (the service should be `active`).
- That it survives a SteamOS update: `~/.config` and `~/.local` live on `/home`, which an
  update keeps; run `status` after the next one.
- Lingering is not switched on: the service runs while the `deck` user is logged in, which Game
  Mode does by itself. If it is found stopped after a reboot into Game Mode, that is the cause.
- `systemctl stop` ends the program at once; its files are written whole or not at all.

## Verify on a Steam Deck

For the owner, on the Deck, once, right after the first Windows release (D12). The game is started
there through Steam, then Battle.net, then Play. Nothing below is claimed to work until a result is
written in. Run the commands in **Desktop Mode**, in Konsole. A phone photo of the
terminal is fine.

What reads the answers: `gamefind::running` and `platform::ProcFs`. Everything they assume about
Wine and Proton is "expected, not yet observed on a device" (the module doc of `gamefind` says
so once); the constants `GAME_EXE_NAMES` and `WINE_LOADERS` and the Proton fixtures there are
corrected from these results.

| # | Do this | Write down |
|---|---------|------------|
| S1 | With the game running (at the character screen), run the loop below. It prints only the first argument of each command line. | The lines. **What is the executable name of the Forever client** (the guess is `Wow.exe`)? What is `exe` (the guess: a `wine64-preloader` under Proton)? Does `argv0` look like a `C:\...` path or a bare name? Do any printed paths start with `/run/host`? |
| S1b | Run the loop once more while the game was started from **Game Mode** (Steam, then Battle.net, then Play). `ssh` from another PC is fine. | Same lines. Is `exe` the same as in Desktop Mode? |
| S2 | The loop again with only the Battle.net window open (game closed), and at the login screen. | Which lines exist in each state. **Does the Battle.net launcher or its Agent ever print a line that looks like the game?** It must not match; list every `.exe` name seen. |
| S3 | `find ~ /run/media -maxdepth 16 -type d -iname _forever_ -ipath '*world of warcraft*' 2>/dev/null` | The path or paths. Is it under `compatdata/<number>/pfx/drive_c/Program Files (x86)/World of Warcraft`, which `<number>`, and is `~/.steam/steam` a link (`ls -ld ~/.steam/steam`)? |
| S4 | `find "<the _forever_ path>" -maxdepth 5 -type d \( -iname interface -o -iname addons -o -iname wtf -o -iname account -o -iname savedvariables \)` | The exact spelling of each name found: `Interface` or `interface`, `AddOns` or `Addons`, `WTF`, `Account`, `SavedVariables`. Two names that differ only by case? |
| S5 | SavedVariables timing: with the ForeverFriends addon installed, run `ls -l --time-style=full-iso "<the _forever_ path>"/WTF/Account/*/SavedVariables/ForeverFriends.lua`, type `/reload` in game, list it again; log out to the character screen and list it again; quit the game and list it again. | Whether the file's time changed after `/reload`, after logout, and after quitting. (The companion reads the file; this says when its data is fresh.) |
| S6 | Is the game folder on the SD card or the internal drive? `findmnt -T "<the _forever_ path>" -o TARGET,FSTYPE,OPTIONS` | The line. An `ext4` card tells case apart, `exfat` or `ntfs` does not; that decides whether the casing in S4 matters. |

```sh
for p in /proc/[0-9]*; do
  exe=$(readlink "$p/exe" 2>/dev/null) || continue
  comm=$(cat "$p/comm" 2>/dev/null)
  case "$exe $comm" in
    *[Ww]ow*|*[Ww]ine*|*[Bb]attle*|*[Aa]gent*)
      echo "$p exe=$exe comm=$comm cwd=$(readlink "$p/cwd") argv0=$(tr '\0' '\n' < "$p/cmdline" | head -n1)";;
  esac
done
```

The core compares a process's working folder (which the kernel shows with links resolved) with
the game folder under both its stored and its canonical name (`platform::game_dir_names`), so a
folder stored through `~/.steam/steam` is still found; S3 shows whether that link exists.

## Not yet run on every system

The pull request that added the core modules above ran on Linux first; the golden suite and the
Windows and macOS paths (`instance`, the junction and link handling, `dataaddon::write`) run in
CI on all three systems only from the commit that fixed the first Windows and macOS run. Read a
green Linux check as covering Linux.
