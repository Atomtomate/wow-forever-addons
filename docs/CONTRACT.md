# The link contract: addon, companion, hub

Version 1 (2026-11-13). This file is the only home of the formats below; the hub
(`Atomtomate/wow-forever-hub`, private) points here instead of restating them. Three parties
build against it:

| Party | Where it runs | Code |
|---|---|---|
| **ForeverFriends**, the addon | inside the game | `addons/ForeverFriends/` (Lua) |
| **the companion** | on each member's PC, beside the game | `companion/` (Go) |
| **the hub** | the group's server | `wow-forever-hub`, the routes under `/api/companion/` and the modules behind them |

```
 game                        member's PC                      hub
 ForeverFriends  --§1 file-->  companion  --§3 signed POST /api/companion/sync-->  characters, "in game"
 ForeverFriendsData <--§2 file--  companion  <--§3 response-------------------------  member list
```

A change to a format is a change to all three parties. Adding an optional field keeps the
version at 1 and old readers ignore it; removing, renaming or re-typing a field bumps the
version in that section, and the reader refuses a version it does not know instead of guessing.
Why the link exists and what it must never carry: `docs/DECISIONS.md` D6 to D8.

## 1. Addon to companion: SavedVariables

The client writes `<game>/WTF/Account/<ACCOUNT>/SavedVariables/ForeverFriends.lua` at logout and
at `/reload`, never in between. One file per WoW account; it holds every character of that
account that logged in with the addon enabled.

```lua
ForeverFriendsDB = {
    version = 1,
    characters = {
        ["Thrallina-Everlook"] = {          -- key: name, "-", realm
            name = "Thrallina",
            realm = "Everlook",             -- "realm" slot: UnitName's 2nd return, else GetRealmName(), else "Unknown"
            class = "SHAMAN",               -- classFilename from UnitClass: the same in every locale
            race = "Orc",                   -- englishRaceName from UnitRace: the same in every locale
            level = 23,
            skills = {                      -- non-header lines of C_SkillInfo in the client's order, the first 40
                { id = 171, name = "Alchimie", rank = 145, max = 150 },
            },
            seen = 1763000000,              -- GetServerTime() of the last read that named the character
        },
    },
    log = { "2026-11-13 20:15:01 login: Thrallina-Everlook level 23" },   -- ring, at most 50 lines
}
```

- The addon records what the client returns and interprets nothing: `skills` carries weapon
  skills and languages too, and which lines are professions is the hub's table (§4), so the
  three parties cannot disagree about it. The localized `name` of a skill stays in this file
  for a person reading it; it is not sent (§3).
- A value the client returns as `nil` or as a secret value is not written; the field keeps what
  it had. An entry without `name` and `class` is not created. `seen` moves only on a
  read in which the client gave name and class. A read of the skill lines that is empty
  (a client that is not ready yet), or in which any line could not be used, keeps the old
  list: a list with one line missing would make the hub drop that profession.
- **The `realm` field** is an opaque string that disambiguates a name; on Forever it carries the
  character's surname, not a realm (owner, 2026-12-06, `docs/RESEARCH.md` §8), and the field keeps
  its name until a rename of all three parties is planned.
  The addon takes it from the second return of
  `UnitName("player")` (on Forever `GetRealmName()` is `""`, `docs/RESEARCH.md` §8), else from
  `GetRealmName()`, and when neither gives a usable (non-empty, non-secret) string it writes the
  fixed `"Unknown"`. The hub matches a member's characters by name, so an entry with a
  placeholder realm is worth more than none. Two characters of one name on two realms with no
  readable realm would share an entry; a character whose realm becomes readable later gets a
  second entry under its new key; the old `Unknown` entry stays, and the hub's same-name rule
  covers the pair.
- The key is opaque: readers use the fields, never split the key.
- A table the client loads back whose `version` the addon does not know is replaced by an empty
  one; the characters come back as they are played.
- The companion reads `version`, and `characters` with the fields above. It ignores `log` and
  any key it does not know. When the same key is in the files of two accounts, the entry with
  the newer `seen` wins. It must not assume a file lists every character: the client may not
  load the file back at login (`docs/RESEARCH.md` §1.3), so a session can start from an empty
  table and write only the characters played in it.
- A file that does not parse (the client is in the middle of writing it) is read again at the
  next tick and never uploaded in part.

## 2. Companion to addon: the data addon

The companion creates and owns the folder `<game>/Interface/AddOns/ForeverFriendsData/` and
nothing in this repository lives there. ForeverFriends names it under `## OptionalDeps`, so the
client loads it first when it exists, and the addon works without it.

The companion writes the folder when it installs the addon, with a `Data.lua` of
`members = {}` and `written = 0`, so that one restart of the game is enough for both folders;
the addon treats an empty list as no list yet.

`ForeverFriendsData.toc`, whose `## Interface` line is copied from the `ForeverFriends.toc` the
companion carries, so that a client patch never marks one of the two out of date alone:

```
## Interface: 16001
## Title: Forever Friends (member list)
## Notes: Written by the Forever Friends companion. Changes here are overwritten.
Data.lua
```

`Data.lua`:

```lua
ForeverFriendsData = {
    version = 1,
    written = 1763064000,                   -- unix seconds, the companion's clock
    members = {
        { name = "Anna", characters = {
            { name = "Thrallina", class = "Shaman", level = 23, main = true },
            { name = "Bankalt", class = "Mage" },
        } },
    },
}
```

- **Every string comes from people typing on the hub, and this file is executed by the game.**
  The companion writes a string only as a double-quoted Lua literal in which `\` and `"` are
  escaped and every byte below 32, and byte 127, is written as `\ddd` with exactly three
  decimal digits (Lua reads up to three, so `\1` followed by a digit would become another
  byte); bytes from 128 up pass through unchanged (UTF-8 names). Numbers are written by the
  companion's own integer formatter. Nothing received from the hub is ever written outside
  such a literal.
- The file is replaced atomically (written beside it, then renamed) and only when its content
  would differ, `written` aside.
- The addon treats the table as untrusted: it checks the type of every field it reads, skips
  what does not fit or lies outside the bounds of §3.3's member list, and never calls, loads or concatenates-and-runs anything from it. Before
  it shows a string it doubles every `|` and drops control characters, so a name cannot carry
  one of the game's chat codes.
- A folder that did not exist when the game started (the first install of either addon) is seen
  only after the game restarts. A changed `Data.lua` in a folder the game already knows is seen
  at the next login or `/reload` (verify in client).

## 3. Companion and hub

The companion talks to four routes under `<hub>/api/companion/`. All take and answer JSON. The
hub's address is an origin, `https://host[:port]`, with no path, query or fragment: the path a
request is signed with (§3.2) must be the path the hub sees. The companion refuses any other
scheme except `http` on a loopback host, which is how the hub is tested. The companion never
follows a redirect. Binary values (`public_key`, `X-FF-Signature`) are standard base64 with
padding (RFC 4648 §4). Requests carry `User-Agent: ForeverFriendsCompanion/<version>`, which
the hub does not read or keep. In a request body, a field whose value is `null` is read as left
out.

A failure answer is always `{ "ok": false, "error": "<one sentence>" }` with a status. Any
status this section does not name, any redirect, and a 200 whose body is not JSON with
`"ok": true` count as "the hub is not reachable".

### 3.1 Linking a PC: the member approves it in the browser

The companion never sees a password and no person ever sees a secret. It makes a key pair, asks
the hub for a short code, and a member who is logged in on the hub approves that code.

1. The companion creates a new Ed25519 key pair for every link it starts and keeps the private
   key in its own config folder, readable by that user only. The private key never leaves the
   PC.
2. `POST /api/companion/link`, unsigned, body at most 4 KiB (else 413):

   ```json
   { "v": 1, "device_name": "JULIAN-PC", "public_key": "<base64 of the 32-byte public key>" }
   ```

   Answer, 200:

   ```json
   { "ok": true, "device": "3f9c2a71d05b88e4", "user_code": "HKRT-BCDF",
     "expires_in": 600, "interval": 5 }
   ```

   `device` (16 lowercase hex) is this PC's id from now on. `user_code` is eight letters from
   `BCDFGHJKLMNPQRSTVWXZ`, shown as two groups of four. `device_name` is cut to 40 characters;
   the hub drops control, format and line-separator characters from it, and an empty result
   becomes `PC`. 400 for a malformed body, a key that is not 32
   bytes, or a key the hub already holds. 429 when the limit is reached: at most 5 link starts
   from one address in 15 minutes and at most 20 pending links on the hub (an expired pending
   link is deleted, not counted); the companion says to try again later.
3. The companion stores the device id, the key, the code and the expiry in its config, then
   shows the code and opens `<hub address>/companion/link?code=<user_code>` in the browser. It
   builds that address itself; the hub does not name a page for it to open. The member, logged
   in on the hub, sees the PC's name, the code and the line "Press Link only if this code is
   shown by the companion on your own PC", with a Link and a Decline button (a form of the
   hub's own, with its session and CSRF check). The hub links only a pending, unexpired device
   whose code matches, read in either case and with or without the dash or spaces; a code
   already used or expired gets a plain message; Decline deletes the pending device. A member
   who is not logged in comes back to the same code after logging in. A link that is not
   approved within `expires_in` seconds is forgotten.
4. Meanwhile the companion asks every `interval` seconds, signed as in §3.2:
   `POST /api/companion/link/status` with body `{ "v": 1 }`. Answer:
   `{ "ok": true, "linked": false }`, or `{ "ok": true, "linked": true, "member": "Anna" }`.
   401 means the link expired or was declined; the companion starts over when the member asks.
   Any answer other than 200, 400 and 401 is asked again at the same interval until the
   expiry. Closed and reopened before the expiry, the companion shows the same code and goes on asking;
   after it, it starts over. It registers its autostart only once `linked` is true.

A member can link several PCs. Each appears on their hub profile by name and can be removed
there, which makes the hub answer that device with 401 from then on.

`POST /api/companion/unlink` (signed, body `{ "v": 1 }`) removes the calling device, linked or
still pending; the companion's own "remove" uses it before it deletes its key. Answer
`{ "ok": true }`; 401 means the device is already gone, and the companion treats that as
done. `link/status` and `unlink` answer 400 `unsupported version` for another `v`,
as `sync` does.

### 3.2 Every other request is signed

Three headers:

| Header | Value |
|---|---|
| `X-FF-Device` | the device id from §3.1: 16 lowercase hex |
| `X-FF-Seq` | a positive integer, greater than every one the hub has accepted from this device, written in decimal digits only: no sign, no leading zero, at most 15 digits |
| `X-FF-Signature` | base64 of the 64-byte Ed25519 signature |

A missing or malformed header is answered 401.

The signature is over these bytes (UTF-8, `\n` is one line feed, no trailing one), where the
path is the request path without a query and the hash is over the body exactly as sent:

```
FF1\n<METHOD>\n<PATH>\n<device id>\n<seq>\n<lowercase hex SHA-256 of the body>
```

The hub reads the raw body (within the route's size limit, else 413 first), hashes exactly
those bytes, and checks in this order, parsing the JSON only afterwards: the device exists
(else 401; a pending device past its expiry does not exist), the signature verifies against
that device's public key (else 401), the sequence number is greater than the last one accepted
(else 409, `{ "ok": false, "error": "stale sequence", "seq": <last accepted> }`). The hub
accepts a number with one atomic update, so two requests with the same number cannot both
pass. A request that passes all three uses up its sequence number whatever the body turns out
to hold, with one exception: a `sync` from a device that is not linked yet is refused with 401
before its number is used.

The companion sends one request at a time, stores the next number before it sends, and uses a
new number for every request, answered or not. On 409 it continues from the returned number
plus one and sends again once; a second 409 in a row counts as a failed request. There is no
clock in this: a PC whose time is wrong still links and syncs.

What this buys: the hub stores public keys only, so a copy of its database cannot act as any
device; a recorded request cannot be sent twice; and the key works for these routes only, never
for the site's pages.

Test vector, which the hub's and the companion's test suites both assert:

```
private key seed   bytes 0x00 to 0x1f
public key         A6EHv/POEL4dcN0Y50vAmWfk1jCbpQ1fHdyGZBJVMbg=
device, seq        0123456789abcdef, 7
method, path       POST, /api/companion/sync
body               {"v":1,"game_running":false}
body SHA-256       637ea0ebc551e160c01667d569224ec68d187f006cb574458cbddef68177bc92
signature          /ugHnkaZUd3KLobU7MuwmJfVZHMDdseFQ0WO5IjfJh0xvHvEWIB8dSWXhpVvPBcxaPCGbtg1srH1wV8UNAsUCw==
```

### 3.3 The sync request

`POST /api/companion/sync`, signed, from a linked device. A device that is not linked yet gets
401.

```json
{
  "v": 1,
  "game_running": true,
  "characters": [
    { "name": "Thrallina", "realm": "Everlook", "class": "SHAMAN", "race": "Orc", "level": 23,
      "skills": [ { "id": 171, "rank": 145, "max": 150 } ],
      "seen": 1763000000 }
  ],
  "outage": { "from": "2026-11-13T19:14:00Z", "to": "2026-11-13T19:31:00Z" },
  "roster_etag": "9f2c41d07a3b55e1"
}
```

| Field | Required | Meaning |
|---|---|---|
| `v` | yes | `1`. The hub answers any other value with 400 `unsupported version`. |
| `game_running` | yes | whether a process of this game installation is running right now |
| `characters` | no | sent when a SavedVariables file changed since the last sync the hub answered with 200, and always on the first sync after linking: the merged entries of every account on this PC, as §1 has them, without the skills' names |
| `outage` | no | after two consecutive failed requests, every request carries it until one is answered: `from` is the first failure, `to` this request, both the companion's clock in UTC. The hub keeps one report per `from`, so a request that was stored but whose answer was lost does not count twice |
| `roster_etag` | no | the `roster_etag` of the member list the companion last wrote, sent only while `Data.lua` in the game folder it now uses still holds that list; not for the empty first file, and not after the game folder changed |

Answer, 200:

```json
{
  "ok": true,
  "member": "Anna",
  "server_time": "2026-11-13T20:00:00Z",
  "accepted": 1,
  "ignored": [ { "name": "Xx", "reason": "unknown class" } ],
  "roster_etag": "d41a07c2e9b3f610",
  "in_game": [ { "member": "Anna", "character": "Thrallina" } ],
  "roster": { "members": [ { "name": "Anna", "characters": [
    { "name": "Thrallina", "class": "Shaman", "level": 23, "main": true } ] } ] }
}
```

| Field | Meaning |
|---|---|
| `member` | the display name the device is linked to |
| `accepted` | how many of the uploaded characters the hub stored |
| `ignored` | at most 10 uploaded characters the hub did not store, each with a reason; `[]` when there are none |
| `roster_etag` | 16 lowercase hex naming the current member list; it changes exactly when the list does. A companion may leave it out of a request to get the list again; the app and the headless program do so on their first sync after they start |
| `in_game` | who is in game now, by the rule at the end of this section: `[]` when nobody; sent on every 200, outside `roster` and `roster_etag`. Missing means the hub does not say (an older hub), not that nobody is. `member` equals a roster `name` byte for byte, at most 160 bytes; `character`, at most 64 bytes, is left out when the hub knows none and is the most recently recorded character (SavedVariables is written at logout and reload), not necessarily the one played now. A reader skips an entry whose `member` is out of bounds, leaves out a `character` that is empty or has the wrong type, treats an `in_game` of the wrong shape as missing, and never fails a sync over it |
| `roster` | the member list, omitted when the request's `roster_etag` already names it |

`accepted` and `ignored` are present exactly when the request carried `characters`.

The member list holds every account on the hub, in order of name. `name` is the display name,
or the username when that is empty. A member's characters come main first, then by name.
`class` is the hub's name (`Shaman`); `level` is left out when the hub does not know it and
`main` when it is false. A member's name is at most 160 bytes, a character's at most 64, and a
member has at most 60 characters; the hub leaves out a character whose name is longer, and a
reader skips an entry outside these bounds and keeps the rest, refusing the list only when
its shape is wrong. Real names, BattleTags and everything
else on a profile stay on the hub.

Other answers:

| Status | When | The companion |
|---|---|---|
| 400 | the body is not JSON, a required field is missing or of the wrong type, `characters` is not an array or holds more than 50 | marks the files it sent as uploaded, logs the error, keeps its schedule |
| 401 | unknown or not yet linked device, bad signature or header, or the device was removed on the profile | stops syncing and says this PC is no longer linked; linking again starts it |
| 409 | stale sequence (§3.2) | continues from the returned number and sends again |
| 413 | body over 128 KiB | as 400 |
| 429 | something in front of the hub asks for less; the hub itself sets no limit on a signed request | waits 300 s; neither a failed request nor a success, so it does not start or end an outage |
| 5xx, no answer, TLS failure, anything else | the hub is not reachable | counts a failed request, keeps the upload for the next try |

What does not make a request fail: a character that breaks a limit (a string over 64 bytes, a
name over 24 characters, a level outside 1 to 60, more than 40 skills) goes to `ignored` with a
reason; an ill-formed `outage` or `roster_etag` is dropped and the rest is processed.

The companion's side of the limits: it sends at most 50 characters, those with the newest
`seen` first, at most 40 skills each, and leaves out a character whose `name` or `realm` is
longer than 64 bytes. The hub stores an outage with its own receive time and drops one whose
`from` is after its `to` or that is longer than 31 days: the companion's clock is not trusted.

Timing: one sync every 60 s while the game runs, every 300 s while it does not, and one at once
when the game starts or exits; the companion looks for the game's process at least every 15 s.
After a failed request it tries again in 30 s; after five failures in a row it tries every
120 s, or at its normal pace where that is faster. Resuming from sleep starts the count of
failures afresh, and failures in the first 60 s after it are not counted: a laptop's own
network coming back is not the hub being down. Sleep is told by the wall clock, since a
clock that stops while the PC sleeps cannot see it.
The hub shows a member as in game while any of their devices' last sync with
`game_running: true` is younger than 150 s, and stops at once on a sync from that device that
says `false`.

Times: `seen` and `written` are unix seconds; `server_time` and `outage` are UTC as
`YYYY-MM-DDTHH:MM:SSZ`, the hub's one stored format.

## 4. What the hub does with an upload

Observable rules, so the addon's and the companion's tests can state them; how they are
implemented is the hub's (`wow-forever-hub`, `docs/DECISIONS.md` D17).

- A character is matched to the member's existing characters by name, ignoring case. Found:
  class, race, level and professions are replaced by the game's; when two of the member's
  characters match, the one created first is updated. Not found: it is added. The role, the
  note and which character is the main stay what the member chose on the site, with one
  exception: a role the game's class cannot have is cleared, as the site's own form does, since
  the hub never stores a role its class table forbids. When the matched character is the main,
  the profile's main class and race follow it, as they do on the site; the profile's main
  role is the member's and a sync leaves it.
- **An older file never overwrites a newer one.** The hub keeps, for each character, the `seen`
  of the newest entry it stored, and ignores an entry whose `seen` is older, with the reason
  `older`. A member's second PC holding last week's file therefore changes nothing. An entry
  with the same `seen` is applied (the addon moves `seen` only on a read that named the
  character, so a level may change under one `seen`). The hub never shows this number.
- `realm` is read and not stored, so two characters of one name on two realms are one
  character on the hub: of several entries with one name in one upload, the one with the
  newest `seen` is used and the others are ignored with the reason `same name`.
- A member holds at most 60 characters; a new one beyond that is ignored with the reason
  `too many characters`.
- A character missing from an upload is left alone. Nothing is ever deleted by a sync.
- `class` is mapped from the client's token; an unknown token means the character is ignored
  with a reason. `race` is mapped likewise; an unknown token, or one whose class the hub's
  race and class table does not allow, does not set a race: a new character gets none, and a
  matched one keeps its own as long as the class from the game allows that race; if not, it
  has none, since the hub never stores a pair its table forbids.
- A skill line is a profession when its `id` is in the table below; other lines are dropped. A
  `rank` outside 1 to 300 is stored without a rank. An entry that carries `skills` has its
  professions replaced by what that list holds, even when it holds none; an entry without
  `skills` leaves the professions as they are, and so does one without `level` for the level.
  The companion leaves `skills` out when the addon's entry has none.

| `class` token | hub | | `race` token | hub |
|---|---|---|---|---|
| `WARRIOR` | Warrior | | `Human` | Human |
| `PALADIN` | Paladin | | `Dwarf` | Dwarf |
| `HUNTER` | Hunter | | `NightElf` | Night Elf |
| `ROGUE` | Rogue | | `Gnome` | Gnome |
| `PRIEST` | Priest | | `Orc` | Orc |
| `SHAMAN` | Shaman | | `Scourge` | Undead |
| `MAGE` | Mage | | `Tauren` | Tauren |
| `WARLOCK` | Warlock | | `Troll` | Troll |
| `DRUID` | Druid | | the two Skyborne races | not known yet: verify in client |

| Skill line `id` | Profession | | Skill line `id` | Profession |
|---|---|---|---|---|
| 171 | Alchemy | | 165 | Leatherworking |
| 164 | Blacksmithing | | 186 | Mining |
| 333 | Enchanting | | 393 | Skinning |
| 202 | Engineering | | 197 | Tailoring |
| 182 | Herbalism | | | |

The class and race tokens and the skill line ids are the ones Classic and retail clients use;
that Forever uses the same is **not verified** until the first run in the client
(`addons/ForeverFriends/README.md`, "Verify in client").

## 5. What crosses, and what never does

To the hub: each character with its name, realm, class, race, level, skill lines and `seen`
(the game's time of the last read that named it); whether the game is running; after a stretch
in which the hub could not be reached, when that stretch began and ended; and, once, when a PC
is linked, the PC's name and its public key. To the game: members' display names and their
characters with class and level.

Never: gold, play time, location, gear, guild notes, chat, anything about other players, and
nothing else about the PC. The hub keeps `seen` only to order uploads (§4) and shows no "last
seen" and no time of a sync or of a PC (its D10 and D15). The one time it does show is about
itself: its Admin page lists when a stretch in which it could not be reached was reported and
how long it lasted, without saying whose PC saw it.

Of the game's files the companion reads one per account, `SavedVariables/ForeverFriends.lua`,
and it writes only inside `Interface/AddOns/ForeverFriends` and
`Interface/AddOns/ForeverFriendsData`, creating `Interface/AddOns` if it is missing. To know
whether the game runs it looks at which programs are running, and at nothing inside them; on
Linux that means, per process, the executable path and short name, and only for a Wine or Proton
loader process or a name match, the first command-line argument (it reads at most the first
4 KiB of the command line and keeps only the part before the first NUL, discarding everything
after it, since later arguments may carry launcher tokens) and the working folder; nothing of it
is stored, logged or sent. Outside the game folder it keeps its own config folder
(the key, the hub's address, its state and a small log), its own program folder, and its
autostart entry.

The headless program for Linux and the Steam Deck (`companion-app/headless`, D10) keeps that
config folder at `$XDG_CONFIG_HOME/forever-friends`, normally `~/.config/forever-friends`, or
where `--config-dir` points: `config.json`, `state.json` (which also holds the time of the last
answer from the hub, shown only by its `status`), `device.key`, `companion.log` with one rotated
copy, and `run.lock`. Its autostart entry is the `systemctl --user` unit
`$XDG_CONFIG_HOME/systemd/user/forever-friends.service`, written by `service install` only once
the PC is linked and deleted by `service remove` and `remove`; it asks `systemctl --user` for that
unit's state and nothing else of the system. It has no program folder: it never copies itself and
runs from where it was put, which `remove` leaves alone. Its member list is the
`ForeverFriendsData` folder above.

The tray app (`companion-app/app`) keeps the same config folder and files, without the unit:
`$XDG_CONFIG_HOME/forever-friends` on Linux, `%LOCALAPPDATA%\ForeverFriends` on Windows and
`~/Library/Application Support/forever-friends` on macOS (the Go program's paths). One loop runs
per PC: whichever program holds `run.lock` in that folder syncs, and the other waits.

### What the Windows installer and the tray app keep on a PC

From Tauri's NSIS template (`tauri-bundler` 2.10.4, the one `tauri-cli` 2.12.4 builds with),
the per-user install mode in `companion-app/app/tauri.conf.json`, and the app's code. Nothing
here has been looked at on a PC yet; the "Verify on the PC" rows in `companion-app/README.md`
check it. Everything is inside the member's own user profile and `HKEY_CURRENT_USER`, except the
WebView2 runtime below. The installer is published by `.github/workflows/release.yml` at the one
address the hub links to:
`https://github.com/Atomtomate/wow-forever-addons/releases/latest/download/ForeverFriends-Setup-windows-x64.exe`
(with a `.sha256` beside it); that file name does not change between versions.

- **Program folder:** `%LOCALAPPDATA%\Forever Friends` (the product name, with a space), holding
  `forever-friends.exe` and `uninstall.exe`. Registry: the Apps list entry
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Forever Friends`, and
  `HKCU\Software\Forever Friends\Forever Friends` (the publisher, then the product), which
  remembers the program folder for the next install.
- **Shortcuts:** `Forever Friends.lnk` in the member's Start menu (`%APPDATA%\Microsoft\Windows\Start
  Menu\Programs`), and on the desktop unless the member unticks "Create desktop shortcut" on the
  installer's last page (ticked by default).
- **WebView2:** if the PC lacks Microsoft's WebView2 runtime, the installer fetches and runs
  Microsoft's bootstrapper (D9, decision 7), which installs the runtime for the whole PC with its
  own Apps entry. Ours never removes it.
- **Autostart entry**, only after the member switches "Start with Windows" on: the value
  `Forever Friends` (the path of `forever-friends.exe`) under
  `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`, and, where Windows already has the key,
  a value of the same name under `HKCU\...\Explorer\StartupApproved\Run` (Task Manager's
  on/off for startup apps). `tauri-plugin-autostart` (through `auto-launch` 0.6) tries
  `HKEY_LOCAL_MACHINE` first and falls back to `HKEY_CURRENT_USER` when refused, which an app
  that runs without administrator rights always is. Switching it off deletes the `Run` value.
- **The app's data folder:** `%APPDATA%\io.github.atomtomate.foreverfriends` (Tauri's app data
  folder, named by the identifier), holding only the `first-start-done` marker.
- **The web view's cache:** `%LOCALAPPDATA%\io.github.atomtomate.foreverfriends\EBWebView`,
  WebView2's profile folder where Tauri puts it by default (verify on the PC).
- **The config folder** `%LOCALAPPDATA%\ForeverFriends` (no space; above: the key, the hub's
  address, its state, the log, `run.lock`) and the two addon folders in the game folder.

**What the uninstaller removes** (Settings, Apps; it first asks to close the app if it runs):
the two files and the program folder, the Start menu and desktop shortcuts if they still point
at our program, the Apps entry, and the `Forever Friends` value under `HKCU\...\Run`. Only if
the member ticks "Delete the application data" (unticked by default) also the app's data folder,
the web view's folder (both `io.github.atomtomate.foreverfriends` folders, whole) and the
`HKCU\Software\Forever Friends` key. **It never removes** the config folder
`%LOCALAPPDATA%\ForeverFriends`, so the PC's key and link survive an uninstall and a reinstall
is still linked; the addon folders in the game folder; the `StartupApproved\Run` value (harmless
without the `Run` value; verify on the PC); a `Run` value under `HKEY_LOCAL_MACHINE`, which only
an app started as administrator could have written; and the WebView2 runtime. To remove a PC
for good, the member removes it from their profile on the site and deletes
`%LOCALAPPDATA%\ForeverFriends` and the two addon folders by hand; the headless program's
`remove` does this on Linux, and the app has no such button yet.
