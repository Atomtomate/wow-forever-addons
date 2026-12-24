# The link contract: addon, companion, hub

Version 1 (2026-11-13). This file is the only home of the formats below; the hub
(`Atomtomate/wow-forever-hub`, private) points here instead of restating them. Three parties
build against it:

| Party | Where it runs | Code |
|---|---|---|
| **ForeverFriends**, the addon | inside the game | `addons/ForeverFriends/` (Lua) |
| **the companion** | on each member's PC, beside the game | `companion-app/` (Rust) |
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
            race_id = 2,                    -- raceID, UnitRace's third return; optional, added 2026-12-23
            level = 23,
            skills = {                      -- non-header lines of C_SkillInfo in the client's order, the first 40
                { id = 171, name = "Alchimie", rank = 145, max = 150 },
            },
            seen = 1763000000,              -- GetServerTime() of the last read that named the character
        },
    },
    addons = { ... },                       -- optional: the member's addons (§3.5)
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
- `race_id` is a whole number, 1 or more. It is there because two races can share one token (§4).
  An addon from before 2026-12-23 writes none, and an entry without it is complete. The companion
  sends it unchanged; a value that is not a whole number from 1 to 2147483648 it leaves out, and
  sends the entry.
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
   shows the code and the address of the page to approve it on,
   `<hub address>/companion/link?code=<user_code>`, and opens it in the browser where it can. It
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

A member can link several PCs, **one per name** (2026-12-23): in the step that links a PC, here or
by §3.4's code, the hub deletes that member's other device of the same `device_name`. So a PC that
is linked again replaces itself, and a member with two PCs of the same name has to rename one. Each
appears on their hub profile by name and can be removed there, which makes the hub answer that
device with 401 from then on.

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
    { "name": "Thrallina", "realm": "Everlook", "class": "SHAMAN", "race": "Orc", "race_id": 2,
      "level": 23, "skills": [ { "id": 171, "rank": 145, "max": 150 } ],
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
| `addons` | no | the PC's addon list, sent when `characters` is (§3.5) |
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

`race_id` in a character is optional: missing, or anything but a whole number of 1 or more, means
no id, and neither the request nor the character is refused for it.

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

### 3.4 Connecting from the site: the `foreverfriends:` link

Added 2026-12-07 (D9, decision 6). **Everything in this section is additive**: the version
stays 1, §3.1 is unchanged and still works, and a hub or app that does not know this section
behaves as before. It replaces typing the address (§3.1 step 3) and matching the code (§3.1
step 3, the approval page) with one button on the hub and one confirmation in the app. The key
pair, the device id, the signed requests and everything after linking are §3.1 to §3.3 as they
stand.

The flow: a member who is logged in on the hub presses **Connect this PC** on the hub's
Companion page. The hub mints a one-time code for that member and hands the browser a link;
the browser asks whether to open Forever Friends; the app shows which hub it would connect to
and asks; on **Connect** it sends the code with a new public key, and the hub links the PC to
the member who minted the code, at once.

**The link.** One shape, every part required:

```
foreverfriends://connect?v=1&hub=<percent-encoded hub origin>&code=<32 lowercase hex>
foreverfriends://connect?v=1&hub=https%3A%2F%2Ffriends.example.org&code=4f0c9e2a7b1d83e65a0f9c7d2e4b6a18
```

- The scheme is `foreverfriends`; the action (the URL's host part) is `connect`, the only one
  there is. `v` is `1`; a later shape bumps it.
- `hub` is the hub's origin exactly as §3 defines it (`https://host[:port]`, no path, query or
  fragment), percent-encoded as a query value. The hub writes its configured public origin
  (`PUBLIC_URL`), never one built from the request's `Host` header.
- `code` is the one-time code below.
- The whole link is at most 512 bytes; the app ignores a longer one.

**The one-time code.** 32 lowercase hex characters: 16 bytes from the hub's cryptographic
random source. Only the hub mints it, only for the member logged in, and only on a `POST` from
that member's own session with the hub's CSRF check (the button is a form), never on a `GET`
or when a page loads, so no link lies in a page, a cache or a history waiting to be used.
The hub keeps its SHA-256 only, with the member and the expiry; it never writes the code into a
log.

- **What it proves:** it is a bearer token. Whoever presents it within ten minutes links a PC
  to the member who minted it; it proves only that someone was handed it, normally by that
  member's own browser on the same PC through the browser's "open this app?" prompt. So **no
  second code to match** is typed or compared, but it does not prove whose PC this is, nor
  whose account the member wanted: a code another member minted and sent along with the real
  hub's address passes the confirmation, which shows only the right site. That is why the app
  asks once more after linking, with the member's name the hub answered ("Is that you?",
  below), and does nothing on the PC's behalf until the member says yes.
- **Lifetime:** 600 seconds from minting. **Single use:** the first redemption that succeeds
  uses it up, in one atomic step, so two redemptions cannot both pass. Minting a new code for a
  member deletes that member's earlier unused ones: at most one is live per member. A used
  code is deleted with its use, an expired one as pending devices are.

**Redeeming it: `POST /api/companion/link`**, the route of §3.1 step 2, unsigned, same
4 KiB limit, with one more field:

```json
{ "v": 1, "device_name": "JULIAN-PC", "public_key": "<base64 of the 32-byte public key>",
  "connect_code": "4f0c9e2a7b1d83e65a0f9c7d2e4b6a18" }
```

The key is new for this link, as in §3.1 step 1. The hub checks, in this order:

1. the body as in §3.1 step 2, and `connect_code` is 32 lowercase hex (else 400);
2. the address's count of link starts (§3.1 step 2: 5 per address in 15 minutes; a redemption
   counts as one start, whatever its outcome) (else 429). The cap on pending links does not
   apply: no pending device is made;
3. the code: its SHA-256 names a code that is unexpired and unused (else 410);
4. the key is not held by any other device (else 400, as in §3.1);
5. then, in one transaction, it deletes the code and creates the device **already linked** to the
   member who minted the code, and that member's other device of the same name goes (§3.1). It
   never answers a request that carries `connect_code` with a `user_code`.

Answer, 200:

```json
{ "ok": true, "device": "3f9c2a71d05b88e4", "linked": true, "member": "Anna" }
```

| Status | When | The app |
|---|---|---|
| 200 | linked | goes on below |
| 400 | malformed body or code, a key the hub already holds | shows the hub's `error` and stops; the code may still be live, but the app has thrown it away |
| 410 | the code is unknown, expired or used (the hub does not say which) | "This link has expired or was already used. On the site, press Connect this PC again." |
| 429 | too many link starts from this address | "Too many tries from this network; try again in a few minutes." |
| anything else | the hub is not reachable (§3) | "Could not reach <hub>. On the site, press Connect this PC again." The attempt is over; the app drops the code and the key |

A 200 without `"linked": true` counts as the hub not reachable (§3).

After the 200 the app stores the hub's origin, the device id and the key in its config as
§3.1 step 3 does (with no code), then sends one signed `POST /api/companion/link/status`
(§3.1 step 4). Only `"linked": true` from it counts: that proves the hub holds the key the app
signs with. 401 means the link failed ("The site did not accept this PC; press Connect this PC
again."); other answers are asked again every 5 seconds for up to 10 minutes, as in §3.1
step 4. When those ten minutes pass without a usable answer the app says "Could not reach <hub>."
and undoes the device as Undo below does. Closing the window while the app is connecting cancels
the attempt, and a device the hub has linked by then is undone the same way.

**"Is that you?"** Then, before anything else, the app shows the member's name from that
answer: "Connected to <hub> as **<member>**. Is that you?" with **That's me** and **Undo**.
Until That's me is pressed the app sends no sync, installs nothing and registers no autostart.
Undo (and closing the window) sends §3.1's `unlink` for the device and deletes its key and
config, as the companion's own "remove" does; when the hub does not answer the `unlink`, the app
deletes them all the same and says to remove the PC on the member's profile. That sentence goes when
the next link's question opens: linking this PC to the same member again replaces that PC (one per
name, §3.1). One left with another member or on another site stays there until it is removed.
Until That's me the link is stored unfinished, without the member's name: after a quit, a crash or
a power cut the PC does not sync, and the app's next start does the Undo. A PC that the hub linked
without the app ever hearing of it stays on the member's profile until this PC is linked to that
member again, which replaces it, or the member removes it. On
That's me the app installs the addon (when that fails it says why and does the Undo), registers its
autostart, starts syncing, and shows "Restart the game once."
The autostart is this flow's alone (setting up by hand leaves it as it is); the same message says
that the app now starts with the computer and that Settings switches it off. When the hub answers a
sync with 401 (the PC was removed on the profile) the app switches the autostart off, whoever
switched it on, and takes down whatever message stands above its first screen. The link carries no
game folder: the app takes the one it has saved or finds in the usual place, and when there is
none it asks for that folder, and installs and syncs once it has it.

**What the app checks before it acts.** The link is untrusted input: anyone can write one,
any web page can ask the browser to open one, and on Windows it arrives as a command-line
argument.

1. **Where it comes from.** Only from the system's handoff: the single-instance message or the
   launch argument. A link (an argument beginning `foreverfriends:`, case-insensitive) is
   taken only when it is the single argument after the program's path; a launch or message
   that carries one beside any other argument, which is what a link breaking out of §5.1's
   quoted `"%1"` would look like, is refused whole. The app has no switch a link could
   smuggle in.
2. **Its shape.** At most 512 bytes. Scheme `foreverfriends`, action `connect`, no user, port,
   path other than empty or `/`, or fragment. `v`, `hub` and `code` each exactly once; another
   parameter is ignored; `v` other than `1` gives "This link needs a newer Forever Friends.
   Update it, then press Connect this PC again." `code` matches `^[0-9a-f]{32}$`.
3. **The hub's origin.** Percent-decoded once, it is an origin by §3's rule and also: `https`
   only (a debug build may accept `http` on a loopback host, for tests; a release build never
   does); no user or password part; a host that is a DNS name, not an IP literal and not
   `localhost`. The app normalises it before showing and storing it: the host in lowercase and
   in its ASCII form (punycode, `xn--…`, so that a look-alike letter cannot pass for another),
   no trailing dot, `:443` dropped. Anything that fails is refused with "This link is not
   valid." and nothing else happens.
4. **Nothing before a click.** The app sends nothing to any address until the member presses
   Connect: no check, no lookup, no preview. A link that arrives brings the window to the front
   with the question:

   > **Connect this PC to `https://friends.example.org`?**
   > Forever Friends will link this PC to your account on that site and send it what the
   > site's Companion page lists. Only press Connect if you just pressed "Connect this PC" on
   > that site yourself.
   >
   > [Connect] [Cancel]

   The origin is shown whole, as it will be used, in a plain monospace line. The focus starts
   on Cancel; Escape and closing the window cancel; Enter does not connect. Connect can be
   pressed only once the window has been in front, with focus, for one second, counted again
   each time it regains focus, so a click meant for the browser's own prompt cannot land on it.
5. **One at a time.** A link for the same origin that arrives while the question is open
   replaces the code it holds and nothing else (pressing Connect this PC again kills the
   earlier code on the hub, so the newest is the live one). A link for another origin while a
   question is open, and any link while a connection is in progress ("Is that you?" included),
   is dropped; the open question stays as it was, so a second link cannot change the origin under
   the member's cursor. One dropped at "Is that you?" still brings the window to the front, because
   that question is what the member has to answer.
6. **A PC that is already linked** does not act on a link and asks nothing. Linked means what
   the core's `is_linked` says: configured and not revoked, so a PC the member removed on the
   site, which the hub now answers with 401, takes the link like a fresh one. To the same hub:
   "This PC is already connected to <hub> as <member>. To connect it to another account, remove
   this PC on <member>'s profile first." To another hub: "This PC is connected to
   <hub A>. The link was for <hub B>. To connect it to another site, remove this PC on your
   profile on <hub A> first." In both the code is never sent and expires on the hub, and the app
   sends its own hub a sync at once (nothing to the address in the link), unless another companion
   on this PC does the syncing: when the PC was removed there, it knows at once and the next link is
   taken. The loop starts afresh for it: an outage it was counting is not reported, and a wait after
   a 429 ends.
7. **A PC with a link in progress** from "Set up by hand" (§3.1, a pending code shown): the
   question is asked as above, and Connect forgets the pending link; its pending device expires
   on the hub.
8. **The code stays secret.** It is held in memory only, never written to the config, the log
   or the screen, and dropped when the attempt ends (linked, refused, cancelled, or the ten
   minutes over). The log may name the hub's origin and the outcome, never the link.

**Typing the address stays, as a fallback** (D9, decision 6, 2026-12-07). The app's setup
window says "Go back to the site and press Connect this PC", with a small **Set up by hand**
below it that opens today's form: type the address, then §3.1 with its code matching,
unchanged. The hub's Companion page names its address under "Set up by hand" for the same
purpose. It covers a browser that will not open the app, and testing against a hub on
loopback. Removing it later is a change to the app alone.

**What the hub does on the page**, observable for the app's tests and the members:

- The Companion page, for a logged-in member, has **Download** (§6) and **Connect this PC**.
  The button is shown only when `PUBLIC_URL` is set and is `https`; a hub that builds its
  address from the request's `Host` header shows no button, only "Set up by hand".
- Pressing it posts the form; the answer is a 200 page (`Cache-Control: no-store`), never a
  redirect (the hub's `form-action 'self'` would block a redirect to another scheme). It
  shows the link as a button, "Open Forever Friends", and may also open it with a script the
  page's own policy allows, with the lines "Nothing happened? Install Forever Friends first
  (Download), then press Connect this PC again. If your browser will not open the app, use Set up
  by hand below." and "The link works for ten minutes, once."
- Once the PC is linked it is on the member's profile like any other, and removing it there
  works as in §3.1.

**What is left to the risk the two questions carry**, recorded so it is the owner's choice: a
link crafted by someone else can connect a fresh install to a hub that is not the group's if
the member presses Connect on an origin that is not theirs, and That's me on the name that hub
invents (the PC then sends that hub what §5 lists and writes its member list into
`ForeverFriendsData`, escaped as §2 requires). A code minted by another member of the same hub,
or leaked from one, links the PC to that member's account only if the member presses That's me
on a name that is not theirs; before that nothing is sent but the PC's name and public key, and
Undo removes the device. A leaked code used on a stranger's PC gets that stranger the member
list until the member removes the PC on the profile, where it shows by name. A PC that is
already linked refuses every link.

#### Checklist for the hub (`Atomtomate/wow-forever-hub`)

- [ ] A table of connect codes: SHA-256 of the code, member, expiry (600 s); minting deletes
  the member's unused codes; expired rows purged as pending devices are.
- [ ] `POST /companion/connect` (session, CSRF, the approval limiter): mints a code, answers a
  `no-store` page that opens `foreverfriends://connect?v=1&hub=<PUBLIC_URL origin>&code=<code>`
  and shows it as a button (no redirect); refuses unless `PUBLIC_URL` is set and `https`; never
  logs the code.
- [ ] The Companion page: **Download** pointing at §6's fixed address (the admin setting
  `companion_download_url` defaults to it), **Connect this PC**, the steps of the flow, and the
  address under "Set up by hand".
- [ ] `POST /api/companion/link` with `connect_code`: the order of checks 1 to 5, the start
  counted against the address, no pending cap, the device created linked in one transaction
  with the code's deletion, 410 for every bad code.
- [ ] One PC per name (§3.1): linking, by the code or by hand, deletes the member's other device of
  the same name in the same transaction.
- [ ] Tests: a code used twice (410), a code past 600 s (410), two concurrent
  redemptions (one wins), a second mint killing the first, a malformed code (400), 429 after five
  starts.

#### Checklist for the app (`companion-app/` here)

- [x] Register the scheme as §5.1 says (the Tauri deep-link plugin's configuration, per user,
  written by the NSIS installer only, no `register_all` at start); forward links to the running
  instance (single instance).
- [x] A parser for the link, in the core with no Tauri dependency, with checks 1 to 3 and tests
  for each refusal (length, scheme, action, duplicates, `v`, code shape, `http`, IP literal,
  `localhost`, user part, path, IDN shown as punycode).
- [x] The question of check 4 (focus on Cancel, the one-second delay from focus), checks 5 to 8,
  "Is that you?" with Undo, and the messages of the status table.
- [x] The redemption in the core's link flow: `connect_code` on `link`, the 200 with `linked`
  (without it, not reachable), the signed `link/status` before the PC counts as
  linked; tests against the fake hub for every row of the table.
- [x] The setup window: "Go back to the site and press Connect this PC", and **Set up by hand**
  for today's form.

### 3.5 The addon list

**Decided by the owner on 2026-12-24 (`docs/DECISIONS.md` D13).** Additive: the version
stays 1, and a site, an app or an addon that does not know this section behaves as before. The
addon asks the game which addons there are and writes them into its own file; the companion cleans
and sends them; the hub shows them to the logged-in members. Nothing of it goes to the game.

**In the addon's file (§1)**, one more optional key beside `characters`, read once per session at
`PLAYER_LOGIN` and replaced whole:

```lua
    addons = {
        list = {                            -- in the client's order, the first 200
            { folder = "Auctionator", title = "|cff00ff00Auctionator|r", version = "312" },
            { folder = "Questie", title = "Questie", version = "11.2.1", off = true },
        },
    },
```

- **What counts as one addon** is what the game's own addon list shows as one line with its groups
  closed. `C_AddOns.GetAddOnMetadata(i, "Group")` names the addon a folder belongs to; a folder
  whose group is another folder in the list is a part of that one and is not written. A folder with
  no usable group, or with one that is not in the list, counts by itself.
- Not written: the game's own (`security`, the sixth return of `C_AddOns.GetAddOnInfo`, is `SECURE`,
  or the folder begins `Blizzard_`), and ours, `ForeverFriends` and `ForeverFriendsData`.
- `title` is `GetAddOnTitle`, as the client gives it: in the member's language, colour codes
  included. `version` is `GetAddOnMetadata(i, "Version")`. Either is left out when the client gives
  none, a secret value or more than 255 bytes.
- `off = true` when `C_AddOns.GetAddOnEnableState(i)`, asked without a character, is 0: switched off
  for every character of the account. Otherwise, and when the client does not say, it is left out.
- A call that raises counts as "the client gives none", as everywhere in the addon: no title, no
  version, no usable group, no `off`. The old `addons` stays, whole, when the count of addons is
  unusable or 0, or when one folder's name is: a list with a hole would look like a removed addon.
- The list carries no time. A login time beside a character's `seen`, which is the logout, would give
  the length of a play session, and §5 promises that play time is never sent.

**In the sync request (§3.3)**, one more optional field:

```json
"addons": { "list": [
  { "name": "Auctionator", "version": "312" },
  { "name": "Questie", "version": "11.2.1", "off": true } ] }
```

- **When:** with `characters` and by their rule: in the first sync after linking, and when a
  SavedVariables file changed since the last sync the hub answered with 200. The game writes the file
  at logout and at `/reload`, so that is about once per evening. Of several accounts on one PC the
  list of the file with the newest character `seen` is sent, whole, among the files that have one
  (the earlier path on a tie). When no account has a list, or the
  request carries no `characters`, the field is left out.
- **`name`** is the title without the client's codes, removed in one pass from left to right (`A||r`
  is `A|r`): `|cAARRGGBB`, `|cn<name>:`, `|r`, `|T...|t`, `|A...|a`, `|K...|k`, `|H...|h` and `|h` go, `||` becomes `|`, `|n`, control characters and runs of
  blanks become one blank, the ends are trimmed. When nothing is left it is the folder's name. It is
  cut to 64 bytes at the end of a character. **`version`** is cleaned the same way and left out when
  empty, over 32 bytes, or a placeholder (it holds two `@` or more, as `@project-version@` does).
- **The size:** at most 200 entries. The largest upload of characters is about 88 KB and 200
  entries at the limits 26 KB more, under the 128 KiB of §3.3. Characters come first: when the
  body would still be larger, the companion leaves `addons` out and logs that.
- The answer does not change, and the list is in neither `roster` nor `roster_etag`.

**What the hub does with it.** `addons` never makes a request fail: when it is not an object with a
`list` array it is read as left out. The hub first drops control, format and line-separator characters
from a `name` and a `version`; then an entry that is not an object, or whose `name` is not a string or
is empty, only blanks or over 64 bytes, is skipped, and so is everything after the 200th entry of
the request, skipped ones counted; a `version` that is not
a string or is over 32 bytes is dropped; only `off: true` means off. The rest
is escaped for HTML like any text. Otherwise:

- The list belongs to the PC that sent it and replaces the one before; a request without `addons`
  leaves it. An empty `list` empties it.
- A member with two PCs is shown with one list: of the PC that was played on last. For
  that the hub keeps with the list the newest `seen` among the characters of the same request (0 when
  none has one; when two are equal, the PC linked last). Lists are not merged.
- It goes with the PC: removed on the profile, unlinked, replaced by one of the same name, or its
  member deleted. A PC that stays linked and is never used again keeps its list until it is removed.
- That time is a copy of one the hub already has, and like it is never shown (§4).
- Every logged-in member sees it, in the member's entry on the Members page, and the member also on
  their own profile: sorted by name, with "off" where it is off. No number of addons, no time, no
  comparison, nothing about a newer version, and no switch to hide it.

**Old and new together.** The hub reads the fields it knows and ignores the others, so an app that
sends `addons` works with a hub that does not know it: checked on 2026-12-24 by sending the field, in
its right shape (then still with a time beside `list`) and in wrong ones, to the hub of 2026-11-13 (`773806e`) and to its `main` (`f83b0d3`).
Each answered 200 and stored the characters. After such a hub is updated the list arrives with the
member's next logout. An older app sends no `addons`; the newer hub then shows no list. An older app
also ignores the new key in the file (§1).

**What stays on the PC:** folder names (except as the name of an addon without a title), any path, the
WoW account's name, which account or character the list came from, an addon's notes and author, and
anything from the saved data or settings of other addons, which nobody reads.

#### Checklist for the hub (first)

- [ ] `devices` gains `addons` (JSON text, default empty) and `addons_seen` (integer, default 0), added
  to an existing database like the columns of `users` and `characters`.
- [ ] `sync` reads `addons` as above, in a pure function; tests for every wrong shape, for the bounds,
  and that `characters` beside a bad `addons` are stored.
- [ ] The list on the Members page, closed until it is clicked, and on the member's own profile; tests
  for two PCs, a removed PC, a deleted member, a name with HTML in it, and that no page shows
  `addons_seen`.
- [ ] The Companion page's "What it sends" names it, with the app version that starts it, and its "What
  it never sends" stays true. A decision entry says what the hub now keeps per PC (its D17 counts it).

#### Checklist for the app and the addon (one pull request, after the hub's; in `app-v0.0.1`)

- [x] The addon: the choosing as a pure function in a file of its own, the reading in `Core.lua`; the
  addon's `## Version` raised, so that an older copy of the app leaves the newer addon alone.
- [x] Specs: groups, a group that is not in the list, the game's own, ours, no title, a secret value
  and an error in every call, more than 200; `C_AddOns` in `spec/support/wow.lua`.
- [x] The core: reading the key, the cleaning, the newest of two accounts, the bounds, the size rule;
  the frozen golden files pass unchanged (the field is left out when there is none).
- [x] Together, before the merge: the addon in the simulated client writes the file, the headless
  program sends it to the real hub on loopback, the page shows it; then the same program against the
  hub of 2026-11-13.
- [x] The app's Settings line ("Sends your characters and keeps the addon up to date.") and the addon's
  `## Notes` name the list too.
- [x] The rows of D13, point 8, in the two sheets that exist.

## 4. What the hub does with an upload

Observable rules, so the addon's and the companion's tests can state them; how they are
implemented is the hub's (`wow-forever-hub`, `docs/DECISIONS.md` D17).

- An entry matches the member's character whose name equals the entry's `name`, or its `name` and
  `realm` joined by one space, ignoring case; the plain name wins when both exist (2026-12-23:
  `realm` carries the surname, §1, and a member may have typed both on the site). When two characters
  match in the same form, the one created first is updated. Found: class, race, level and
  professions are replaced by the game's, and a name that differs from the game's only in case
  takes the game's spelling; a character matched through the joined form keeps its name as typed.
  Not found: it is added. The role, the
  note and which character is the main stay what the member chose on the site, with one
  exception: a role the game's class cannot have is cleared, as the site's own form does, since
  the hub never stores a role its class table forbids. When the matched character is the main,
  the profile's main class and race follow it, as they do on the site; the profile's main
  role is the member's and a sync leaves it, unless the game's class cannot have it, in which
  case it is cleared (2026-12-23).
- **An older file never overwrites a newer one.** The hub keeps, for each character, the `seen`
  of the newest entry it stored, and ignores an entry whose `seen` is older, with the reason
  `older`. A member's second PC holding last week's file therefore changes nothing. An entry
  with the same `seen` is applied (the addon moves `seen` only on a read that named the
  character, so a level may change under one `seen`). The hub never shows this number.
- `realm` is read for the match and not stored. Of several entries with one name in one upload,
  whatever their realms, the one with the newest `seen` is used and the others are ignored with
  the reason `same name`.
- A member holds at most 60 characters; a new one beyond that is ignored with the reason
  `too many characters`.
- A character missing from an upload is left alone. No character is ever deleted by a sync.
  (The addon list is replaced whole, §3.5.)
- `class` is mapped from the client's token; an unknown token means the character is ignored
  with a reason. **The race: a `race_id` in the table below decides it, whatever `race` says;
  otherwise the `race` token decides; when neither is known the entry sets no race.** Nor does
  it when the hub's race and class table does not allow the race so decided for the class. With
  no race set, a new character gets none, and a matched one keeps its own as long as the class
  from the game allows that race; if not, it has none, since the hub never stores a pair its
  table forbids.
- A skill line is a profession when its `id` is in the table below; other lines are dropped. A
  `rank` outside 1 to 300 is stored without a rank. An entry replaces the
  character's professions only when its `skills` names at least one profession of the table. An
  entry without `skills`, with an empty list, or with a list that names none leaves the
  professions as they are (2026-12-23: every list carries weapon skills and languages, and the
  game may report a profession under an id the table lacks, so such a list does not prove that
  the character has none). A character that drops its last profession therefore keeps it on the
  site until the member edits it there. An entry without `level` leaves the level as it is.
  The companion leaves `skills` out when the addon's entry has none.

| `class` token | hub | | `race_id` | `race` token | hub |
|---|---|---|---|---|---|
| `WARRIOR` | Warrior | | 1 | `Human` | Human |
| `PALADIN` | Paladin | | 3 | `Dwarf` | Dwarf |
| `HUNTER` | Hunter | | 4 | `NightElf` | Night Elf |
| `ROGUE` | Rogue | | 7 | `Gnome` | Gnome |
| `PRIEST` | Priest | | 2 | `Orc` | Orc |
| `SHAMAN` | Shaman | | 5 | `Scourge` | Undead |
| `MAGE` | Mage | | 6 | `Tauren` | Tauren |
| `WARLOCK` | Warlock | | 8 | `Troll` | Troll |
| `DRUID` | Druid | | 95 | `Skyborne`: names no race, see below | Skyborne (High Order) |
| | | | 96 | `Skyborne`: names no race, see below | Skyborne (Windshaper) |

| Skill line `id` | Profession | | Skill line `id` | Profession |
|---|---|---|---|---|
| 171 | Alchemy | | 165 | Leatherworking |
| 164 | Blacksmithing | | 186 | Mining |
| 333 | Enchanting | | 393 | Skinning |
| 202 | Engineering | | 197 | Tailoring |
| 182 | Herbalism | | | |

The class and race tokens and the skill line ids are the ones Classic and retail clients use.
Checked on 2026-12-23 against Blizzard's own data for Forever, not in the game: the Battle.net
Game Data API (`eu.api.blizzard.com`, `static-forever-eu`, which resolved to
`static-1.60.1_70399-forever-eu`) and Forever's UI source (`Gethe/wow-ui-source`, branch
`forever`, build 1.60.1.71619).

- **The nine skill line ids are confirmed.** The API's profession index gives these ids these
  names. It also lists 185 Cooking, 356 Fishing, 129 First Aid and a test entry, which stay out
  of the table.
- **The nine class tokens are confirmed.** The API lists the nine classes, and the client's own
  `Blizzard_NewPlayerExperience/Camelot/Blizzard_TutorialData.lua` has a table, `ClassData`,
  with exactly these nine keys, looked up by `UnitClass`'s second return. In the game, `WARLOCK`
  was seen on 2026-12-06 (`docs/RESEARCH.md` §8).
- **The eight race tokens are confirmed**, and the Skyborne token is `Skyborne`: the same file
  looks up `UnitRace`'s second return in tables whose keys are `Human`, `Dwarf`, `Gnome`,
  `NightElf`, `Scourge`, `Orc`, `Troll`, `Tauren` and `Skyborne`. In the game, `Gnome` was seen
  on 2026-12-06.
- **One token, two races.** The API has two Skyborne races, 95 High Order Skyborne (Alliance)
  and 96 Windshaper Skyborne (Horde); the client's source has the one key, and
  `Blizzard_GlueParent/Camelot/GlueScreenTags.lua` has nine race tags for the ten races. The
  token therefore does not say which of the hub's two Skyborne races a character is; `race_id`
  does (approved by the owner on 2026-12-23). The hub leaves the token `Skyborne` unmapped, so an
  entry that has it without a known id sets no race.
- **The ten race ids are confirmed**: the API's race index gives these ids these names. That
  `UnitRace`'s third return is this id is what the client's documentation says (`raceID`).

Only the game can still show (`addons/ForeverFriends/README.md`, "Verify in client", items 2
and 4): what `UnitRace` returns on a character of each Skyborne race, and whether the line
that carries a profession's rank has the id in the table. The API gives each profession one
tier with an id of its own (2937 to 2948), and the client's skills frame
(`Blizzard_UIPanels_Game/Camelot/SkillsFrame.lua`) keeps only lines whose `parentSkillLineID`
is 0, so the list may hold child lines too.

## 5. What crosses, and what never does

To the hub: each character with its name, realm, class, race (token and id), level, skill lines
and `seen` (the game's time of the last read that named it); whether the game is running; after a
stretch in which the hub could not be reached, when that stretch began and ended; and, once, when a PC
is linked, the PC's name and its public key, and with them the one-time code of §3.4 when it is
connected from the site. Also (§3.5) the title and version of each addon the game lists
and whether it is switched off. To the game: members' display names and their
characters with class and level.

Never: gold, play time, location, gear, guild notes, chat, anything about other players, and
nothing else about the PC. The hub uses `seen` to order uploads (§4), to name the character of
someone in game and to pick which PC's addon list is shown (§3.5); it shows no "last
seen" and no time of a sync or of a PC (its D10 and D15). The one time it does show is about
itself: its Admin page lists when a stretch in which it could not be reached was reported and
how long it lasted, without saying whose PC saw it.

Of the game's files the companion reads one per account, `SavedVariables/ForeverFriends.lua`
(the addon list of §3.5 comes in it too: no other addon's folder or saved data is opened),
and it writes only inside `Interface/AddOns/ForeverFriends` and
`Interface/AddOns/ForeverFriendsData`, creating `Interface/AddOns` if it is missing. To know
whether the game runs it looks at which programs are running, and at nothing inside them; on
Linux that means, per process, the executable path and short name, and only for a Wine or Proton
loader process or a name match, the first command-line argument (it reads at most the first
4 KiB of the command line and keeps only the part before the first NUL, discarding everything
after it, since later arguments may carry launcher tokens) and the working folder; nothing of it
is stored, logged or sent. Outside the game folder it keeps its own config folder
(the key, the hub's address, its state and a small log), its own program folder, and its
autostart entry. The one address it asks besides the hub's, and the one file it downloads and
runs, are §5.3.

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
`~/Library/Application Support/forever-friends` on macOS. One loop runs
per PC: whichever program holds `run.lock` in that folder syncs, and the other waits.

### 5.1 The link type the app registers

Added 2026-12-07 with §3.4; additive. The tray app registers one URL scheme, `foreverfriends`,
so that the hub's "Connect this PC" link opens it, and nothing else: no other scheme, no file
type.

On Windows it is registered **per user**, never for the whole machine, under
`HKEY_CURRENT_USER\Software\Classes\foreverfriends`:

| Key | Value | Data |
|---|---|---|
| `foreverfriends` | (Default) | `URL:io.github.atomtomate.foreverfriends protocol` (`URL:<identifier> protocol`, as Tauri writes it) |
| `foreverfriends` | `URL Protocol` | empty string |
| `foreverfriends\DefaultIcon` | (Default) | `"<program>",0` |
| `foreverfriends\shell\open\command` | (Default) | `"<program>" "%1"` |

`<program>` is the full path of the installed app in its installer folder. These are the
values Tauri 2's NSIS installer writes for a deep-link scheme, and the app takes them as they
come. The installer is the one writer: the app never registers the scheme itself at start (a
stray copy, such as a build in Downloads, would take the key over). The uninstaller deletes the
whole `foreverfriends` key when its command names this install's program, as Tauri's does, and
leaves a key another install wrote. Nothing is written under `HKEY_LOCAL_MACHINE`. The key is
part of what the app keeps outside the game folder. What the app does with a link it receives
is §3.4.

On macOS (the app's `Info.plist`, `CFBundleURLTypes`) and the Linux desktop (a `.desktop` file
with `MimeType=x-scheme-handler/foreverfriends;`) the same scheme arrives with piece 6. The
headless program (D10) registers nothing and is set up by hand.

### 5.2 What the Windows install keeps

From Tauri's NSIS template (tauri-bundler 2.10.4) and the app's code; per user, nothing under
`HKEY_LOCAL_MACHINE`. *Verify on the PC* marks what was not seen yet.

| What | Where | Uninstaller |
|---|---|---|
| Program | `%LOCALAPPDATA%\Forever Friends` | removes |
| Apps entry, install path | `HKCU\...\Uninstall\Forever Friends`, `HKCU\Software\Forever Friends` | removes the first; the second only with "Delete the application data" |
| Shortcuts | Start menu; desktop (ticked by default) | removes |
| Autostart (from That's me in §3.4, or when switched on; off again when the PC was removed on the profile) | value `Forever Friends` in `HKCU\...\CurrentVersion\Run`, and in `...\Explorer\StartupApproved\Run` | removes the `Run` value; leaves the other (verify on the PC) |
| App data, web view cache | `%APPDATA%\` and `%LOCALAPPDATA%\io.github.atomtomate.foreverfriends` (`EBWebView`, verify on the PC) | only with "Delete the application data" (unticked) |
| Config (key, link) | `%LOCALAPPDATA%\ForeverFriends` | never |
| WebView2 runtime, if it was missing | Microsoft's, its own Apps entry | never |

### 5.3 How the Windows app updates itself

**Decided 2026-12-23 (`docs/DECISIONS.md` D11).**
Additive; nothing changes for the hub or the addon. Only the tray app on Windows does this; the
headless program asks nobody but the hub.

**What it asks.** A minute after its start and then every six hours, while the game is not running,
its window is closed and no link is in progress (on a PC without a saved game folder the game is
looked for in the usual places, as the setup form does):

```
GET https://github.com/Atomtomate/wow-forever-addons/releases/latest/download/latest.json
```

```json
{
  "version": "0.0.2",
  "platforms": {
    "windows-x86_64": {
      "url": "https://github.com/Atomtomate/wow-forever-addons/releases/download/app-v0.0.2/ForeverFriends-Setup-windows-x64.exe",
      "signature": "<the content of the .sig file: base64, minisign, naming the version>"
    }
  }
}
```

**What that tells the other side.** GitHub, and the file host it redirects to, see the PC's internet
address, the time and `User-Agent: tauri-plugin-updater/<its version>`. Not sent: the app's version,
the member, the hub's address, any id or cookie. GitHub counts downloads per file, publicly. The
hub learns nothing of it.

**What it downloads.** Only when `version` is higher than its own: the installer at `url` (about
3 MB), held in memory. It is thrown away unless `signature` verifies against the public key built
into the app **and** names the same version as `version`. `latest.json` itself is not signed and is
trusted for nothing else.

**Where it puts it.** The verified installer goes to
`%TEMP%\Forever Friends-<version>-updater-<random>\Forever Friends-<version>-installer.exe`. The app
does not delete it; Windows' own clean-up of `%TEMP%` may. The config folder gains `update.json`:
when it last asked, how that ended in words, and which version it last started to install and when
(the same version is not tried again for a day). Nothing in it is sent.

**What it runs.** That file, once, as the member's own user, with
`/S /UPDATE /R /ARGS --updated`: silent, keep the autostart entry and the shortcuts, start the app
afterwards and tell it so, so that it opens no window. The app then ends. The installer writes what
§5.1 and §5.2 list and nothing else. The new app installs the addon it carries at its start, as always.

## 6. The download the hub links to

Added 2026-12-07; additive. The hub's Companion page links to one fixed address that names no
version:

```
https://github.com/Atomtomate/wow-forever-addons/releases/latest/download/ForeverFriends-Setup-windows-x64.exe
```

- The release workflow attaches the Windows installer under exactly that file name,
  `ForeverFriends-Setup-windows-x64.exe`, to every release of the Windows app; it may attach a
  copy with the version in its name beside it.
- GitHub's `releases/latest` is the one release marked **Latest**: never a draft or a
  pre-release. So a release of the Windows app is a full release, published (not a draft), and
  marked Latest.
- **Every other release in this repository is published with `--latest=false`** (or as a
  pre-release): today's `headless-v*` releases, and any later one without the installer. Otherwise GitHub marks
  it Latest as soon as it is created, `releases/latest` moves to a release without the
  installer, and the hub's Download answers 404.
- A test build that friends should not get yet is a pre-release; it does not move the address.
- *(D11, §5.3.)* Every release of the Windows app also carries `latest.json`, under
  exactly that name; its `url` names the release by its tag, never `latest`.
- The address is public and needs no login: this repository and its releases are public, the
  hub is not (D9). The hub shows the button only to logged-in members because the page is
  theirs, not because the file is secret.
