# Decisions

Append-only. A decision changes by a new entry, not an edit.

## D1 — One repository for all the group's addons (2026-11-09)

`addons/<Name>/` each with its own TOC and tests; lint, CI, the simulated client and the
feedback-loop scripts are shared. One place for the facts about the client, one junction
script, one CLAUDE.md. An addon moves to its own repository only if it is published on its own.

## D2 — Forever is treated as a retail-lineage client (2026-11-09)

Interface `16001`, API family of retail 12.1.5, modern auction house (`C_AuctionHouse`),
secret values. Verified against Blizzard's Forever UI source and two live Forever addons
(`docs/RESEARCH.md` §0, §1.2). Classic Era knowledge is background only. Revisit if the client
proves otherwise on day one (`docs/HANDOFF.md`).

## D3 — Three testing tiers, honest about their reach (2026-11-09)

1. **busted** on pure-logic files (no client globals), and on client-facing code through a
   small home-grown simulated client (`spec/support/wow.lua`) that models frames, events,
   timers, SavedVariables and secret values. Ours, not a third-party mock: it stays as small as
   what the addons need. Runs in CI and before every commit.
2. **A headless UI simulator** (Osso/wow-ui-sim has a Forever profile) for load errors and
   frame trees, once it proves usable; pinned version, throwaway container, no secrets.
3. **The real client** for behaviour: the auction house exists nowhere else. Every claim a
   test cannot prove is listed as "verify in client" with the exact line to run.

## D4 — The feedback loop is SavedVariables plus Remote Control (2026-11-09)

The game loads the checkout through a directory junction; after a `/reload` a script copies the
addon's SavedVariables file into `data/` (git-ignored) and parses it into a summary; the
assistant reads it through Remote Control on the owner's PC. Lua errors come the same way via
BugSack's SavedVariables. No network from the addon, no desktop daemon, no cloud upload of
game data. Until the client loads SavedVariables back reliably, addons are designed so that a
fresh file each session is acceptable (export-only), and read-back is a later step.

## D5 — Read, never act (2026-11-09)

No addon here calls a protected auction-house function or anything that spends gold, moves
items, casts or moves the character. Market data is read with `ReplicateItems` (one full scan,
rate-limited by the client) or browse queries within the documented 100 calls per minute, and
only while the auction house window is open and the player pressed a button. This keeps the
addons inside Blizzard's addon rules and inside the group's tone (the hub's D10).

## D6 — The first addon the group installs is ForeverFriends, the link to the hub (2026-11-13)

The owner changed the order: "the first addon should be a custom one, that connects the players
with the website", and it "should sync players registered on the website, their ingame chars,
their online status and, maybe, addon list". MarketScan is merged (PR #1) and stays the second
addon; it has not run in the client yet.

ForeverFriends does two things in the game. It records the character being played (name, realm,
class, race, level, skill lines) into SavedVariables at login, on a level-up, when skills change
and at logout. And it shows the hub's member list, who is whose character, behind `/ff`. It
reads its own character and nothing else, calls no protected function and automates nothing
(D5). The addon list of each member comes in the pull request after version one (the owner's
choice); the formats in `docs/CONTRACT.md` leave room for it and version one does not collect it.

## D7 — A companion program on each member's PC carries the data (2026-11-13)

An addon cannot reach the network, and the client writes its SavedVariables file only at logout
and `/reload`. Something outside the game has to carry data both ways, and live online status
needs something that is running while the game is. Three ways were put to the owner:

- a small companion program per member (chosen);
- the addon alone with copy and paste between game and site: no extra program, but no online
  status on the site and a sync only when someone bothers;
- only the owner's PC as a gateway, the addons talking to each other over the guild addon
  channel: nothing to install but the addon, but the site would only be as fresh as the owner's
  last logout.

The companion is written in **Go and shipped as one executable** (the owner's choice over a
PowerShell script: it runs on Windows, macOS and Linux, and Go is a language the owner wants in
use). It:

1. **installs the addon it carries inside itself** into the game's AddOns folder, and replaces
   it when a newer companion is run. No CurseForge, no zip to unpack (the owner, 2026-11-13);
2. uploads the characters when a SavedVariables file changes;
3. tells the hub once a minute that the game is running, which is the online status;
4. writes the hub's member list where the addon can load it;
5. **checks that the hub is reachable** (the owner, 2026-11-13) and, after a stretch in which it
   was not, reports that stretch with the next request that gets through, so the owner learns
   about downtime as members' PCs saw it.

What it never does: read the game's memory, touch any other file under `WTF`, send anything
that `docs/CONTRACT.md` does not list, run anything it downloaded, or update itself. It uses
the Go standard library only; a dependency is asked for first, like a Lua library.

This replaces part of D4 for this addon. D4's "no desktop daemon" no longer holds. Its "no
network from the addon" stands: the addon still does no I/O. Its "no cloud upload of game
data" becomes "game data goes to the group's own hub and nowhere else". D4's loop (junction,
pull script, Remote Control) stays the developer's feedback loop.

Releases are GitHub Releases of this repository, built by CI when the owner pushes a tag; the
hub's profile page links to the latest one. The executable is unsigned, so Windows SmartScreen
warns each member once. Windows is the supported platform for version one: setup, autostart
and the background run are built for it. On macOS and Linux the same program builds and, started
by hand, links the PC, uploads the characters and writes the member list. What those two lack
in version one: no autostart on either; on macOS the program does not look for the game at all,
so nobody shows as in game from a Mac; on Linux whether the game is found when it runs under
Wine is not known. Files are published for Windows, Linux and macOS. (The plan's direction review, 2026-11-13, found these narrowings recorded only in review
files.) Asked whether anyone plays on a Mac, the owner answered the same day: "we have mac and
linux users". So these two are not a footnote: finding the game on macOS and under Wine or
Proton on Linux, a macOS download and autostart on both are the work right after version one
(`docs/IDEAS.md`), and until then a Mac or Linux player links, uploads and gets the member
list, but does not show as in game.

## D8 — What crosses the wire, and what does not (2026-11-13)

`docs/CONTRACT.md` is the one home of the three formats: SavedVariables (addon to companion),
the data addon (companion to addon) and the sync request (companion and hub). The hub points at
it. The rules that shape them:

- **To the hub:** characters with class, race, level and skill lines, and whether the game is
  running. **To the game:** members' display names and their characters. Nothing else: no gold,
  play time, location, gear or chat, and nothing about players who are not members.
- **Online status means "the game is running", without a character name.** The client writes
  the addon's file only at logout, so while someone plays, the newest name the companion can
  know is the one from their previous session. A wrong name is worse than none.
- **No times are shown.** The hub shows nobody's last sync or last session (its D10 and D15).
- **A sync never deletes.** A character missing from an upload is left alone, because the
  client may not load SavedVariables back at login (`docs/RESEARCH.md` §1.3) and a file can
  hold only the characters of one session.
- **One companion links one member.** Every WoW account on that PC counts as theirs. Two
  members sharing a PC is a case version one does not handle (`docs/IDEAS.md`).
- **The member list is typed by people and executed by the game**, so the companion writes it
  under the escaping rule in `docs/CONTRACT.md` §2 and the addon treats it as untrusted.
- **A PC is linked by a logged-in member in the browser, and every request it sends is
  signed.** The first draft had the member paste a secret line from their profile into the
  companion. The owner, 2026-11-13: "Why can't we authenticate this? The companion tool
  provides the login, get some token, that token is used to authenticate? ... Think about
  secure alternatives as well", and of the four ways then put to them (browser approval;
  browser approval plus signed requests; a password typed into the companion; the pasted line)
  chose browser approval plus signed requests. So: the companion makes a key pair and shows a
  short code; the member approves that code on the hub, where they are logged in; the hub keeps
  only the public key; each request carries a signature and a rising sequence number
  (`docs/CONTRACT.md` §3.1, §3.2). No person ever sees a secret, the hub's database holds none,
  a recorded request cannot be sent twice, and a PC is cut off from the member's profile. The
  member list goes only to PCs linked this way. Linking adds two things to what reaches the
  hub: the PC's name, so the member can tell their PCs apart, and its public key.
- **The hub keeps the game's time of a character's last read and never shows it.** Two
  reviewers of the hub's side found that a member with two PCs could have last week's file
  from one overwrite today's from the other. Asked whether the hub may keep that time, hidden,
  only to refuse an older upload, the owner chose "Store it, never show it" (2026-11-13). So
  "nothing else" in the first rule above reads with `docs/CONTRACT.md` §5, which lists every
  field that crosses, `seen` and the outage stretch included.
- **Revised 2026-12-06: "no gear" no longer holds.** Asked whether worn items may cross the
  wire for the tooltip feature (`docs/FEATURES.md` F1), the owner answered: "I cannot remember
  that and it is not a decision I would make now." What a character has may be sent to the hub
  and to the members' games once the contract says which fields; until `docs/CONTRACT.md` names
  them, nothing new is sent. Gold, play time, location and chat stay out, and so does everything
  about players who are not members.
- **D13 (2026-12-24) adds to "to the hub":** the names and versions of a member's addons and
  which are switched off. "To the game" does not change.

## D9 — The companion becomes a desktop app in Rust and Tauri 2, tray-first (2026-11-14)

The owner, in the companion-app coordinator session (2026-11-13 and 14), asked for "a shippable
executable that gives a companion app (in windows I expect this to be optionally in the startup
and with a tray icon, extendable with linking discord)", and chose Rust with Tauri 2: "I think
tauri is a good option"; "I wanted to get a bit into rust anyway. It feels like the correct
lightweight choice for a small scale project like this". The priorities behind the choice:
"language irrelevant, one person project, should feel native and reactive", and above all
painless adoption: "All users of this will be in my friend group and I want to provide them an
experience that is as easy as possible, without solutions that feel like 'custom'/'shaky' or
'home built, we need to work on it ourselves'. They do not come to this project voluntarily
(like for an open source project somebody discovers) so having an absolutely painless adoption
cycle is key."

**The app is tray-first.** No window exists until the member asks for one: a web-view window
costs memory beside the game. It lives in `companion-app/`. Optional autostart on Windows, a
tray icon, a window for setup and status on demand, and room for a Discord item later.

**Alternatives that were weighed**, with why they lost (the ranking, the case against Tauri and
what would flip it are `docs/RESEARCH.md` §7):

- **C# with Avalonia 12** came second: a window that looks like Windows without styling work and
  the best headless tests, but a resident runtime of 60 to 120 MB, a tray menu that Avalonia
  draws itself on Windows, and hand-made release steps for macOS and Linux.
- **A tray library with no framework** (the Go program with `fyne.io/systray`, or the same in
  Rust) came third: the smallest and nothing can look foreign, but no window to grow into (and a
  first-run window is needed, because Windows 11 hides a new tray icon in the overflow), and the
  installer, updater and macOS and Linux packaging are assembled by hand.
- **Go with Wails 3** is Tauri's twin in Go and would keep the existing language, but 3.0.0 was
  tagged on 2026-10-26 after years of alpha: three weeks of stability is not "nothing shaky". It
  is worth a second look after six quiet months.
- **Electron** is what every WoW companion uses and the most trodden path, but ships a browser
  (about 373 MB on disk, 110 to 280 MB for an empty window) that must be re-released several
  times a year: it fails "quiet beside a game".
- **A page in the browser served on loopback** needs no window toolkit, but a browser tab as the
  settings is the home-built signal the owner ruled out, and it needs a hardened local server.
- **Java or Python toolkits** need a resident runtime (a JVM of 150 MB and up) or a frozen Python
  build (the worst case for antivirus), and their trays are weak on Linux.

The research's strongest case against Tauri is recorded with it: the existing Go program behind
an ordinary installer and a small updater would give friends nearly the same experience sooner,
and on Windows a Tauri window costs more memory while open than Electron's in the one benchmark
found. Tray-first is the answer to the second point; whether the web view's processes exit when
the window closes is checked on the owner's PC in piece 1.

**What it replaces in D7.** These sentences no longer hold: that the companion "is written in
**Go and shipped as one executable**", and "It uses the Go standard library only; a dependency
is asked for first, like a Lua library" (the owner: "This may be an old rule from another
project. We do not have this 'no dependency' rule here"); and, with them, the console setup of
the Go companion (`companion/README.md`). What stands: D7's five jobs (install the carried
addon, upload characters, report that the game runs, write the member list, check that the hub
is reachable) and its "what it never does" list, including "run anything it downloaded, or
update itself", which the owner has agreed to change (decision 2 below) but which stands until
the decision entry that designs updates replaces it. D7's paragraph on
releases stands until piece 5 of the plan (`docs/HANDOFF.md`) replaces it; its platform
paragraph is carried by piece 6. D7's text is not edited (this file is append-only); read it
with this entry, as D7 is read with D4. What the app keeps on a PC (an installer's folder, the
autostart entry, its data folder and the web view's cache) must be named in `docs/CONTRACT.md` §5
before a release reaches members (piece 4 or 5). One fact in
D7's release paragraph was too kind: an unsigned program does not warn "each member once" but at
every new version, because reputation is per file hash (`docs/RESEARCH.md` §7.1).

**The Go companion** in `companion/` (v0.1.0, never run on a real PC, never tagged) stays in the
tree as the reference implementation and test oracle until the Rust app reaches parity. The
core of the app is ported to a Rust library crate with no Tauri dependency and proven against
the Go program byte for byte with golden files generated from it.

**What is public and what is private.** The owner: "The repository is just the code! Careful!
When talking about private, I mean the actual instance that is being hosted, where all the data
lives." and "I like the semi-public route". So this repository and its releases are public, and
the hosted hub instance and its data are private, invite-only. It follows that GitHub Releases
is an acceptable download channel, and that neither the app nor this repository may contain the
hub's address or any instance data: it reaches the app through a "Connect this PC" link on the
hub page (decision 6 below).

**Assets.** The owner: "we need to take care of the non-free assets we are using. Those are still
possible for our private instance, but need to be replaced with license free ones for the
releases (the custom skin package can then be installed through a private hub feature)". So
nothing non-free is in this repository or in a release. Every bundled asset (app icon, tray
icon, installer art, fonts) is original or freely licensed, with its source and licence recorded
next to it. Blizzard's art stays on the private hub. The skin package as a hub feature is
deferred ("Not really necessary" for now), and the hub's code stays private "for the
foreseeable future". Today this repository holds no image, font or sound file; in the game, an
addon may refer to the client's own textures by path without shipping them.

**Decisions that were open**, each the owner's. A recommendation marked as such is the
coordinator session's or its research's. The owner answered 1 to 6 in the coordinator session on
2026-11-14 ("1. I am fine and from what I can tell, the costs for private certificates are below
$100, 2. yes, 3. ok, this is not a day0 item, tho, 4. yes, 5. let's see later, 6. user provides
it"). The owner then changed answer 6 the same day (see 6) and answered 7 with "OK". Each
answer follows its item; only 5 stays open.

1. **Signing, and the Windows trust prompts.** Unsigned, an installer shows a browser warning and
   a SmartScreen warning, and is blocked outright where Smart App Control is on. A certificate in
   the owner's own name (roughly EUR 65 to 290 a year in the EU) shows that name to friends but
   likely still warns, since reputation needs hundreds of installs; whether it passes Smart App
   Control is not verified. Free signing for open source needs an OSI licence, and this
   repository has no `LICENSE` file. The Microsoft Store (private audience) is the only route
   with no warning, at the price of Microsoft's review with a demo account. Apple notarization
   costs USD 99 a year. *Recommendation (the research):* a certificate in the owner's name if
   there is any budget; first, let the owner see the unsigned prompts on the PC (piece 1). The
   research ruled out open-source signing and the Store's public listings for privacy reasons
   that the owner's public/private line no longer supports: those routes are open and unexamined.
   **Decided in principle:** the owner: "I am fine and from what I can tell, the costs for
   private certificates are below $100". So Windows builds for members are signed with a
   certificate issued to the owner as a private person, the owner's legal name shown as
   publisher. (The research's quoted range, from search summaries, was EUR 65 to 290 a year.)
   Still to settle before piece 5: which certificate authority, whether its signing works from
   GitHub Actions with the key on a token or in the CA's cloud, and what Smart App Control does
   with the result (all unverified). macOS notarization was not addressed and stays open.
   **2026-12-06, the owner: ship unsigned for now.** A session checked the options for a
   certificate in the owner's own name, signed from GitHub Actions (prices from web-search
   summaries, because the issuers' pages were blocked from the session): SSL.com Individual
   Validation with eSigner cloud signing, about USD 129 plus about USD 135 a year for eSigner tier 1
   prepaid (about USD 264 a year), the only one that officially signs from CI; Certum Open Source
   in the cloud, about EUR 49 a year, and Certum Standard in the cloud, from EUR 209, both needing
   a TOTP code from a phone for each signing session, so no unattended CI signing. Azure Artifact
   Signing takes individuals only from the US and Canada. The free routes were SignPath Foundation
   (needs an OSI licence; publisher shown is "SignPath Foundation") and the Microsoft Store with a
   private audience (each friend's Microsoft account listed, a review for every update, MSIX needed
   for Microsoft to sign). The owner found the paid options too expensive for a hobby project and
   the free routes unacceptable: "let's ship unsigned for now. I really do not like this microsoft
   move to exclude personal free software. we will later need to look for ways to circumvent this
   money making scheme". So Windows builds stay unsigned: friends click through the browser warning
   and "Windows protected your PC" (More info, Run anyway) once on first install; later versions
   arrive through the app's own updater, which does not bring SmartScreen back (§7, not yet built).
   A PC with Smart App Control on blocks the installer outright; that friend has to switch it off.
   Still open: a legitimate no-cost route to signing, to be looked for later; revisit if Smart App
   Control blocks a friend. This supersedes "Decided in principle" above only on the certificate;
   the rest stands.
2. **Self-update.** D7 says the companion never runs anything it downloaded and never updates
   itself. Painless adoption argues for silent updates. *Recommendation (the research):* updates
   verified against an Ed25519 key whose public half is built into the app and whose private half
   signs in CI or offline and is never on the hub; fail closed, refuse a lower version. Needs the
   owner's word, a new D-entry that changes D7 on purpose, and a change to `docs/CONTRACT.md`
   before any code (piece 7). Where the update manifest comes from (the hub, as the research
   assumed, or the public releases) is part of that decision.
   **Decided in principle:** the owner: "yes". The app will update itself, so D7's "never ...
   update itself" is to change. The design (the research's recommendation above, and where the
   manifest and files come from) is not decided by this: it needs its own decision entry and the
   `docs/CONTRACT.md` change before any code, in piece 7.
3. **Discord.** Account linking and any bot belong on the hub; the app needs only a menu item that
   opens the hub. Only Rich Presence would live in the app. *Recommendation (the research):* the
   menu item once the hub has a page for it; Rich Presence only after the owner looks at what it
   would show (D8).
   **Decided:** the owner: "ok, this is not a day0 item, tho". The recommendation is accepted,
   and both are backlog, not part of the first release (`docs/IDEAS.md`).
4. **The Go companion's end, and the first release.** *Recommendation (the coordinator):* remove
   `companion/`, its workflow and `go.mod` once the app reaches parity (piece 5), never tag
   v0.1.0, and make the Tauri app the first release.
   **Decided:** the owner: "yes". `companion/`, its release workflow and `go.mod` are removed
   once the app reaches parity (piece 5); v0.1.0 is never tagged; the Tauri app is the first
   release.
   **2026-12-23: done** in pull request 27.
5. **A licence file.** Whether this repository gets one; it bears on decision 1 and on what
   anyone may do with public code. No recommendation recorded.
   **Deferred:** the owner: "let's see later". Stays open.
6. **How the hub's address reaches the app.** The "Connect this PC" link (a custom URL scheme
   carrying the address and a one-time code, confirmed in the app) was the idea on the table; it
   changes `docs/CONTRACT.md` §3 and needs the hub's side. The owner first answered "user
   provides it". Asked to hear the case for the link again, the coordinator gave its advantages
   (no typing or copying; a mistyped address is the likeliest first-run failure for a
   non-technical friend; address and approval travel in one step; it behaves like other apps)
   and its costs (work on the hub and the app and a contract change; a registered link type on
   the PC; an inbound door that must show the hub it would connect to and ask first; it works
   only once the app is installed), and recommended: "Typing the address once is fine for
   getting the first working version to you, and the link is the right finish before friends are
   onboarded ... build without it now, and add it as its own piece before the first release to
   friends." The owner: "that is good. do it instead".
   **Decided:** the link is how the hub's address reaches the app for the friends. A button on
   the hub page, for a logged-in member, opens the installed app through a custom URL scheme
   carrying the hub's address and a one-time code; the app shows which hub it is about to connect
   to and asks before it acts; what the link carries is untrusted input. It is its own piece,
   with the hub's side and the `docs/CONTRACT.md` §3 change first, and lands before the first
   release that reaches friends. Until then the member (in practice the owner, testing) types or
   pastes the address once at setup, as in the Go companion; whether that stays as a fallback is
   for the link's piece to propose. The skeleton registers no URL scheme: it arrives with the
   link.
   **2026-12-07, the link designed.** The owner wants a one-click way for the friends to test the
   app and the addon: "It is ok if they need to work around the windows smart screen ... but
   they will not be executing individual commands or copying files manually." Asked how testers
   get the site's address into the app, the owner chose to build this link first; on the
   coordinator's recommendation that the hub's Companion page carry the Download button but
   point it at the public GitHub Release asset rather than host the file, the owner answered "go
   ahead". The design is `docs/CONTRACT.md` §3.4 (the link and its one-time code), §5.1 (what the
   app registers) and §6 (the download address), all additive. *Proposed, for the owner:* typing
   the address stays as a fallback behind "Set up by hand" (the coordinator recommends keeping
   it; §3.4 is written with it), and the risk that remains after the app's two questions (§3.4,
   its last paragraph) is accepted.
   **2026-12-23, confirmed by the owner** (through the organizing session): the app is built as
   §3.4 is written, typing the address stays as the fallback behind "Set up by hand", and the
   risk §3.4 names is accepted. Later that day the organizing session changed two rules of §3.4 to
   keep the app small: no "Try again", and a quit before That's me is undone at the next start.
   The owner reads both in pull request 25. Asked there whether That's me should keep switching
   "Start with Windows" on, the owner answered "Keep autostart". After the joint run the organizing
   session added two rules: a member has one PC per name (§3.1, the hub's side), and a PC that was
   removed on the profile stops starting with the computer until the next That's me.
7. **The Windows installer and WebView2.** Tauri's NSIS installer has a
   `webviewInstallMode` (Tauri's "Windows Installer" guide, read 2026-11-14 from
   `tauri-apps/tauri-docs`):
   `downloadBootstrapper`, the default, downloads Microsoft's WebView2 bootstrapper and runs it
   when the runtime is missing; `embedBootstrapper` ships the bootstrapper inside our installer
   (about 1.8 MB), which still fetches the runtime from Microsoft; `offlineInstaller` embeds the
   whole runtime installer (about 127 MB, no internet needed); `fixedVersion` ships a runtime of
   our own (about 180 MB); `skip` installs nothing, and the app "WILL NOT work" where the
   runtime is missing, though WebView2 is part of Windows 10 (from 2018) and 11. The first two
   mean the installer runs something it downloaded, which D7's "never ... run anything it
   downloaded" was not written for. *Recommendation (the coordinator):* allow the bootstrapper as
   a named exception: it is Microsoft's own signed installer for an operating-system component,
   it runs only when that component is missing, and an install that fails for a missing runtime
   is exactly the "shaky" experience the owner ruled out. Piece 1 may build with the default
   meanwhile, because nothing reaches members before the owner decides.
   **Decided:** put to the owner as "I recommend allowing Microsoft's installer to be fetched
   when the runtime is missing", the owner answered "OK" (2026-11-14). The Windows installer may
   download and run Microsoft's WebView2 bootstrapper when the runtime is missing
   (`downloadBootstrapper`). This is a named exception beside D7's "never ... run anything it
   downloaded": it is the installer, not the app; it is Microsoft's signed installer for an
   operating-system component; and it runs only when that component is missing.

**Open points for the pieces**, not decisions yet:

- Whether "Start with Windows" may be switched on before the PC is linked. `docs/CONTRACT.md`
  §3.1 step 4 says today that the companion registers its autostart only once `linked` is true;
  a different order changes that line first.
- The app's version number and the addon's: the Go companion and the addon share one number
  because the executable carries the addon (`README.md`, "Releasing the companion"); whether the
  app keeps that rule is for piece 5. (2026-12-23: that section went with the Go program. The
  release workflow already takes the app's number from `companion-app/Cargo.toml`, apart from the
  addon's; the owner has not confirmed it.)
- The application identifier piece 1 chose, `io.github.atomtomate.foreverfriends`, names the
  app's data folder and its registration with the system and is expensive to change after a
  release: the owner confirms it before the first one.

## D10 — The first release target is a friend's Steam Deck (2026-12-06)

*The order below was replaced on 2026-12-23: D12.*

The owner, in the companion-app coordinator session (2026-12-06), asked for a first iteration
to be shipped to a friend's Steam Deck. And on how it gets there: "We have an installer app that
is developed in another session which will take care of how to get stuff onto the deck,
including companion app and addon. The companion app should eventually handle addon management
on the deck".

**Decided.** The first release target is a friend's Steam Deck (Linux, the game under
Proton). It comes ahead of the Windows release that the plan in `docs/HANDOFF.md` put first.
Getting the companion and the addon onto the Deck is the job of the separate installer app,
developed in another session; its repository is not yet known here. The seam between the two
programs is being agreed by the coordinator and is **open**. Addon management on the Deck by the
companion is a later goal, not part of the first iteration.

**The coordinator's plan, not the owner's word.** On the Deck the core runs in a small headless
program as a `systemctl --user` service, because Game Mode has no tray and no desktop
autostart. The Tauri window is optional there. Unverified, and to be checked on the real Deck:
game detection under Proton, whether a user service runs in Game Mode and survives a SteamOS
update, and the Proton prefix path.

## D8, revised: the window may show a character beside "in game" (2026-12-06)

The owner, 2026-12-06: "a small gui up and running soon that shows who is online with which
character". D8's second bullet kept the character out because the newest name the companion can
know is from the previous session. **Decided, wording to confirm with the owner:** the hub's
`in_game` list (`docs/CONTRACT.md` §3.3) may carry `character`, optional, and the app shows it
as "in game, last on <character>", never as who is being played. The limit stays: it is the most
recently recorded character, wrong for one session after a switch. Removing it from the window is
one line in `companion-app/app/ui/main.js`; the contract field is optional, so the hub can stop
sending it.

## D11 — The companion app updates itself (2026-12-23)

The owner agreed to the idea on 2026-11-14 (D9, decision 2) and on 2026-12-23 said "start on the
self-update". **Decided** the same day, on this design: "yes, accept the design with one Approve per
release". It has to be in `app-v0.0.1`: a version without it can only be replaced by hand.

**What a member is told.** "Forever Friends updates itself while you are not playing: the sign by
the clock goes away for a few seconds and comes back. You do nothing, and if an update fails you
keep the version you have."

**What it changes.** D7's "never ... run anything it downloaded, or update itself" becomes: the app
runs nothing it downloaded **except its own installer, signed with the owner's key and newer than
itself**. The rest of D7's list stands. What it asks, stores and runs: `docs/CONTRACT.md` §5.3.

1. **When.** It asks a minute after the start and then every six hours, only while the game is not
   running, its window is closed and no link is in progress; otherwise it looks again a minute
   later, and once more before installing. No question, no progress bar, no notification, and after
   an update no window opens by itself, also on a PC that is not linked. There is no switch to turn
   it off. *Reason:* the restart would cut "in game" or a question short, and nothing may nag.
2. **When it fails.** No network, a wrong signature or a blocked installer: the running version
   goes on. One version is installed at most once a day, so a failing install cannot restart the
   app in a loop. One gap: the app has to end before its files are replaced, so an installer that
   dies midway leaves no icon until the next start of the app.
3. **Files come from the public GitHub release marked latest**, where the first install comes from
   (§6). *Not the hub:* one more thing to serve and keep up, and an app that is not linked knows no
   hub.
4. **Tauri's updater plugin (2.14.1), not own code.** Read in its source, with tauri-cli 2.12.4 and
   tauri-bundler 2.10.4: every install checks the signature and no setting turns that off; only a
   higher version counts. The list that names the version is unsigned, so an old signed installer
   could be offered under a high number; `requireSignedVersion` (off by default) closes that and is
   **on** here. With `installMode: "quiet"` our per-user installer shows no window, needs no
   administrator and keeps autostart and shortcuts. Without the plugin's `zip` feature it adds 28
   crates to the Windows build: rustls with `ring` and Windows' own certificates, no `aws-lc-rs`, no
   new C toolchain. The page gets no permission: Rust alone calls it. *Own code* would be fewer
   crates, but a signature check and an installer hand-over that only we maintain.
5. **The key.** The owner makes the pair on their PC. The public half goes into
   `companion-app/app/tauri.conf.json`; while it is empty there, the app does not look for updates
   and the release job fails. The private half goes into a password manager and into a GitHub
   **environment** named `release`, which only `app-v*` tags may use and only after the owner's
   approval, given only for a tag the owner has just asked for. *Reason:* a workflow on any pushed
   branch can read a plain repository secret, and sessions push branches. The key has no password:
   it would lie beside the key in both places.
   - **Lost:** installed apps accept nothing more. A new pair, and every member installs one
     version by hand, with the Windows warning. Hence the backup.
   - **Leaked:** the key alone reaches nobody; the thief must also publish here or answer as
     GitHub. Make a new pair, release one version that carries the new public half and is still
     signed with the old key (its pull request lifts point 6's comparison for that release), then
     replace the secret. Whoever misses that version installs by hand once.
6. **The release job** splits in two. The first builds and tests as today and never sees the key.
   The second, in the environment `release`, installs Tauri's pinned tool itself, not from the
   first one's cache, signs the installer with its version, writes `latest.json` and publishes all
   at once. It fails before publishing when the secret is missing or is not the partner of the
   public half in the app.
7. **Proof without the owner's PC.** A CI job on the Windows runner builds two versions with a
   throwaway key and serves the list itself. It installs the lower one, closes its window (while it
   is open, nothing may be asked) and offers in turn: the higher one signed with another key; the
   lower installer under a high number (both fetched and refused, the app still running); the real
   higher one, which must be running afterwards; the lower one, where the list must be asked for
   and the installer not.

**Not covered.** A release that cannot start cannot repair itself; the way back from a bad one is a
higher number. The signature does not help against someone who controls the owner's GitHub account.
The Steam Deck's program, macOS and Linux do not update themselves by this; `latest.json` has room
for them, each in a piece of its own (D10 stands).

## D12 — Windows first, then the Steam Deck (2026-12-23)

**Decided** by the owner on 2026-12-23: the first release goes to the friends on Windows
(`app-v0.0.1`), and the Steam Deck comes right after it. This replaces the order in D10; the rest of
D10 stands.

## D13 — The addon list of each member (2026-12-24)

**Decided by the owner on 2026-12-24.** Formats, limits and the checklists for
building: `docs/CONTRACT.md` §3.5.

**What a member sees.** In each member's entry on the Members page there is a line "Addons"; a click
opens the names and versions of the addons that member has in the game, with "off" behind one that is
switched off. The same list stands on their own profile, under "Game link".

```
Anna
Anna Example · Anna#1234 · Steam
v Addons
    Auctionator 312
    Details! 13405
    Questie 11.2.1 (off)
```

Nothing else is shown: §3.5 has what stays off the page. A member without a list has no such line.

1. **Where.** The Members page, because the hub has no page of another member: a profile is seen by
   its owner alone. *Not a page per member:* a new page for one list.
2. **The addon asks the game**, and the list travels in the file the app already reads.

   | | The addon asks (chosen) | The app reads the game folder |
   |---|---|---|
   | Fresh | after the next logout or `/reload` | within seconds |
   | Knows | what the game's own list shows: title, version, parts of one addon, switched off | folders and files; the client's grouping would have to be guessed |
   | §5's promise | stays: one file per account | every addon's `.toc`, and files per character under `WTF` |
   | Size | about 85 lines of Lua, 180 of Rust | more Rust, and rules for `.toc` variants and languages |

   Nobody needs this list within seconds, and "the app reads one file per account" is worth keeping.
3. **One addon is one line of the game's own list with its groups closed.** The client sets a `Group`
   for every folder and says which are its own (`docs/RESEARCH.md` §6). Ours are left out. "Off"
   means off for every character of the account, so the list does not change with the character.
4. **It is sent with the characters**, not by a comparison of its own. That is as rare (when the game
   wrote its file), needs no new state, and repairs itself: a site that did not know the field gets
   the list at the next logout.
5. **Kept per PC, in two new columns of `devices`**, so it goes with the PC and with the member. Of
   two PCs the one played on last is shown, told by the characters' `seen`, which the hub already has:
   the list brings no time of its own, because a login time beside it would give away play time.
6. **What a member is told.** They read it on Home, in the announcement an admin puts there before
   `app-v0.0.2` is published: "From the next version on, Forever Friends also shows the others which
   addons you use." It also stands under "What it sends" on the Companion page, from the day the site
   can take it. Whoever connects after that has the question in the app point there. *The gap:* the
   app updates within hours, so a friend who does not open the site first learns it later. A line in
   the app's window would not close it: no window opens after an update (D11).
   *2026-12-24, the owner:* the list goes into the first Windows version, `app-v0.0.1`. Every friend's
   first version sends it and "What it sends" on the Companion page tells them before they install, so
   the gap is closed and the announcement on Home is not needed.
7. **Order.** The hub, then the app with the addon in one pull request. `app-v0.0.1` does not wait;
   `app-v0.0.2` with the list also shows that the app updates itself (rows U1 to U4). If the hub's
   half is merged before the server's next update, one update is enough; nothing breaks if it is not.
   *2026-12-24, the owner:* the list is in `app-v0.0.1`, so it is merged before the tag and checked on
   the PC before it. Rows U1 to U4 are tried with whatever `app-v0.0.2` brings.
8. **Proof.** Specs with a simulated `C_AddOns`, the core's and the hub's tests, and the three real
   programs run together in the cloud, once more against the hub of 2026-11-13. Left for the game,
   in "Verify in client" of `addons/ForeverFriends/README.md`:
   - with one addon of many folders installed,
     `/run for i=1,C_AddOns.GetNumAddOns() do local n,t,_,_,_,s=C_AddOns.GetAddOnInfo(i) local m=C_AddOns.GetAddOnMetadata print(n,t,s,m(i,"Group"),m(i,"Version"),C_AddOns.GetAddOnEnableState(i)) end`:
     do its parts name it as their group, what do the game's own say, is the last number 0 for one
     switched off for all characters?
   - after `/reload`, does `/dump ForeverFriendsDB.addons` match the game's list with **All** chosen
     in its menu and the groups closed?

   And one row in "Verify on the PC" of `companion-app/README.md`: after a logout the Members page
   shows the same list, with readable names.
9. **Size.** The hub: `db.js`, `companion.js`, `devices.js`, `app.js`, `views.js`, `style.css`, about
   100 lines and 100 of tests. Here: a new Lua file, `Core.lua`, and in the core `savedvars`, `wire`,
   `syncer` and one new module, about 265 lines and 250 of tests. No new dependency.

The headless program for the Steam Deck uses the same core and addon, so this holds there unchanged.
