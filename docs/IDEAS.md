# Ideas and future plans

The durable backlog; entries are updated, never deleted. Status words: **next**, **later**,
**parked** (needs something external), **dropped** (with the reason).

- **ForeverFriends, the link to the hub** — merged 2026-11-13 (D6 to D8), not yet run on a real PC
  or in the game. The addon records the character being played and shows the hub's member list; a
  companion program installs it, uploads the characters, reports that the game is running and checks
  that the hub is reachable. The wire formats are `docs/CONTRACT.md`.
- **MarketScan** — merged (PR #1), not yet run in the client. One-button full scan of the
  auction house, per-item minimum buyout, median, quantity and auction count, stored compactly
  in SavedVariables with a timestamp. Its "Verify in client" list is still open.
- **Addon list per member** — next, right after ForeverFriends version one (the owner,
  2026-11-13). Name, version and enabled state of each installed addon, shown on the member's
  hub profile. `C_AddOns` has the calls (`docs/RESEARCH.md` §6). Waits only so version one
  stays small.
- **Whose character is this, in the tooltip** — next. One line on a player's tooltip when the
  name is a member's character. Waits for a look at the tooltip hook in the real client, where
  unit names can be secret values (`docs/RESEARCH.md` §6); a tooltip that errors nags on every
  mouse-over.
- **Who of us is online, shown in the game** — later. From the guild roster or the friends
  list, or from the addons greeting each other over an addon channel. Waits for the client
  checks of those calls.
- **The character's name next to "in game"** — taken 2026-12-06 by the D8 revision, as "in game,
  last on <character>": the most recently recorded one, because the client writes SavedVariables
  only at logout and `/reload`. The live name stays unknowable while someone plays; it unparks
  only if the client flushes the file earlier, or addons relay it.
  Measured on the owner's PC, 2026-12-06: no file names the current character before logout,
  and the combat and chat logs stay empty until then. One route is left: `WTF/Config.wtf` gets
  `lastCharacterIndex` 15 to 25 s after entering the world, an index into
  `WTF/Account/<account>/character-list-order.txt`, which lists ids, not names. If those ids are
  what `UnitGUID("player")` returns, the addon can record the id and the companion can name the
  character while it is played. Next: that one comparison in the game.
- **Reading the game's screen for live data** — parked by the owner, 2026-12-06 ("for the
  moment we can also defer the live capture"). The addon would paint coded pixels and the
  companion read them from the window. Blizzard's terms prohibit third-party software that
  "intercepts, 'mines', or otherwise collects information from or through any Games"; capture
  itself is tolerated (streaming) and a read-only tool is unlikely to be noticed, but it is not
  authorised, pixel bots use the same technique, and the addon's purpose is plain in a public
  repository. If unparked: read only, nothing from combat, nothing secret, the member switches
  it on, and the owner's account first. Data after the game has stopped is enough for now.
- **Companion on macOS and Linux: find the game, a macOS download, autostart** — next, right
  after version one. The owner, 2026-11-13: "we have mac and linux users". In version one a Mac
  or Linux player links, uploads and gets the member list, started by hand, but never shows as
  in game: the program does not look for the game on macOS, and on Linux a game under Wine or
  Proton runs as the loader, not as a file in the game folder (matching the process's command
  line is the likely way; nobody has tried it). Needs someone with a Mac and someone on Linux
  to run the checks. Which comes first, this or the addon list, is the owner's to say. Since D9
  (2026-11-14) this is done in the companion app, not the Go program: piece 6 of the plan in
  `docs/HANDOFF.md`. Since D10 (2026-12-06) the Deck part (Linux, game detection under Proton, a
  user service) is piece 9 and comes first; macOS and the Linux desktop stay in piece 6.
- **Companion: a tray icon** — taken into D9 (2026-11-14): the companion app is tray-first, built
  in piece 1 of the plan in `docs/HANDOFF.md`.
- **Companion app: updates itself** — later, piece 7. The owner said yes on 2026-11-14 (D9,
  decision 2), so D7's "never updates itself" is to change. Before any code: a decision entry
  with the design (the research recommends updates verified against a key built into the app,
  the private key signing in CI or offline, never on the hub) and where the files come from (the
  public releases or the hub), and the change to `docs/CONTRACT.md`.
- **Companion app: signing for Windows** — next, before piece 5. The owner accepts a certificate
  in their own name as a private person (D9, decision 1, 2026-11-14). To settle: which
  certificate authority, whether its signing works from GitHub Actions, and what Smart App
  Control does with a newly signed file. `docs/RESEARCH.md` §7.1.
- **Companion app: macOS notarization** — parked on the owner's word. Apple's Developer ID costs
  USD 99 a year; without it a Mac friend goes through System Settings to open the app.
- **"Connect this PC" link** — the app's half is built (pull request 25), the hub's half is open;
  piece 8 of the plan in `docs/HANDOFF.md`, before the first
  release that reaches friends (D9, decision 6: the owner, 2026-11-14, "that is good. do it
  instead"). A button on the hub page opens the installed app through a custom URL scheme with the
  hub's address and a one-time code; the app shows the hub and asks before it acts. Waits for the
  hub's side (`Atomtomate/wow-forever-hub`).
- **Companion app: a Discord item** — later, not in the first release (the owner, 2026-11-14: "not
  a day0 item"). Account linking and any bot belong on the hub; the app needs only a menu item
  that opens the hub's page for it. Waits for the hub to have one.
- **Companion app: Discord Rich Presence** — later, not in the first release. The only Discord
  feature that would live in the app itself; it would show what the member is doing to their
  Discord friends, so it needs the owner's look at D8's "what crosses" first.
- **Companion app: hub pages inside the app** — later. Showing a hub page in the app's window
  instead of the browser. Waits for the app's window to exist (piece 4) and for someone who
  misses it.
- **Hub skin package** — deferred by the owner ("Not really necessary"). Blizzard's art stays on
  the private hub and never enters this repository or a release (D9); a skin package installed
  through a hub feature belongs to `Atomtomate/wow-forever-hub`'s backlog, not here.
- **Companion: two members on one PC** — later. One companion links one member (D8); a mapping
  from WoW account to member would lift that. Unparks when a couple asks.
- **Companion installs MarketScan too** — later, once MarketScan has run in the client.
- **Price history and tooltips** — later. Needs the client to load SavedVariables back
  (`docs/RESEARCH.md` §1.3); until then every session starts empty.
- **Prices on the hub** — later. Upload a scan summary to the Forever Friends hub so the group
  sees prices on the site. The transport would be the companion (D7); needs a decision about
  what the hub stores.
- **Headless UI simulator in CI** — later. Osso/wow-ui-sim with the Forever profile, for load
  errors; D3 tier 2.
- **Lua Language Server annotations** — later. Ketho's vscode-wow-api for the editor; no
  Forever set yet, retail's is the closest.
- **Publishing on CurseForge or Wago** — later, only if an addon is useful beyond the group.
  The BigWigs packager handles it; whether it knows Forever as a flavour is unverified.

- MarketScan realm: `addons/MarketScan/Core.lua` stores `GetRealmName()`, which is `""` on Forever; take it
  the way ForeverFriends does (`docs/RESEARCH.md` §8).
