Reviewed at `8a635d7`.
**Verdict:** not ready — the design holds and can be built, but D13 asks for a yes without naming the new time it sends (with the logout time already sent, it gives the length of a play session), one PC row is in no step, and §3.5's rule for a failed read contradicts itself. All fixes are text.
**Decisions:**
- recorded (D13): shown to every member, on Members and on the own profile, no hiding; the addon asks the game; one line per group, ours left out; sent with the characters; kept per PC; told by an announcement; hub first, then `app-v0.0.2`.
- in `docs/CONTRACT.md` §3.5 only, not in D13 or the PR body: a second hidden time, `addons_seen`, stored on the hub.
- silent: the addon list comes before macOS and Linux (finding 9); the fleet pointer moves (finding 10).

**Measured:** 233 lines added, prose only; D13 is 66 lines against about 60. It estimates the building (hub 100 + 100 of tests, here 265 + 250) but states no test-time budget; the building plan owes one. No code, so no architecture angle. No suite run.

### 1. direction · medium · `docs/CONTRACT.md:621` — `addons.seen` is the login time, so the upload now carries the length of the last play session, and D13 does not say that a time crosses
Proof: the list is read once at `PLAYER_LOGIN` (login or `/reload`); `Core.lua:122` moves the character's `seen` at `PLAYER_LOGOUT`; both are in one file, one request, and stored (`devices.addons_seen`, `characters.seen`). §5 (`:827`) and the hub's Companion page say "Never: play time"; `:701` says that page "stays true". The owner was asked before the character's `seen` was kept (D8); D13, D8's new line (`docs/DECISIONS.md:154`) and the PR body name only names, versions and "off".
Fix: at logout, stamp the list with the same `seen` as the character, so no second moment crosses; and say in D13 that the hub keeps this time, hidden, to choose between two PCs.

### 2. direction · medium · `docs/HANDOFF.md:14` — row 6 of "Verify on the PC" is in no step, and row 10 comes before the rows that need a linked PC
Proof: step 1 lists rows 1 to 5, 7, 8, 10, step 3 only C1 to C13 and row 11. Row 6 ("In game") needs the hub's `in_game`, which `773806e` does not have and `f83b0d3` has, so it belongs after the site's update; row 9 is missing too. Row 10 removes the PC, then L5 starts "Once linked". Also `:10`: "need nothing from the site's server", but rows 3, 4 and 10 need the site running.
Fix: row 6 into step 3; row 9 into step 1 or named as skipped; row 10 after L6; "need no update of the site".

### 3. correctness · medium · `docs/CONTRACT.md:640` — what the addon does when a read fails is stated two ways, and three cases are not stated
Proof: "a read that raises keeps the old `addons`" against `:636` and `:639`, where a title, version or state the client does not give is left out; in `Core.lua:14` a call that raises "reads as no value". One raising `GetAddOnEnableState` therefore means either no update at all or no `off`. Not stated: an entry whose folder name is unusable; `GetServerTime()` giving nothing; a changed file with a list but no usable character, where the app omits `characters` (`wire.rs`, `skip_serializing_if`) and `addons` is "sent when `characters` is".
Fix: one sentence each: title, version, group, state: a raise counts as "not given"; folder name or time unusable: keep the old list; `addons` goes whenever the file changed, with or without characters.

### 4. direction · low · `docs/CONTRACT.md:704` — the checklists leave out three texts the feature makes incomplete
Proof: the app's Settings say "Sends your characters and keeps the addon up to date." (`companion-app/app/ui/main.js:330`); the addon's `## Notes` say "Records the character you play" (`ForeverFriends.toc:3`); the hub's D17 says it keeps "Three values, none on any page" (its `docs/DECISIONS.md:350`), and a fourth arrives. An already linked friend reads the first two, not the Companion page.
Fix: two items in the app and addon checklist, one (a decision entry) in the hub's.

### 5. correctness · low · `docs/CONTRACT.md:654` — the cleaning of a name depends on an order the text does not give
Proof: `A||r` is "A|r" when read once from left to right, "A|" when `|r` is removed first. On the hub, a name of U+200B alone passes "empty or over 64 bytes", then loses its format character: an entry without a name (the app removes control characters only).
Fix: "in one pass, left to right"; on the hub, clean first, then check for empty and 64 bytes.

### 6. correctness · low · `docs/DECISIONS.md:552` — the check in the game can fail although the addon is right
Proof: in the game the list opens on the current character (`Blizzard_AddOnList/AddonList.lua`, `UpdateDefaultAddOnCharacter`), while `off` means off for all; an addon switched off for this character only looks off there and has no `off` in the dump.
Fix: add "with All chosen in the list's menu".

### 7. direction · low · `docs/CONTRACT.md:745` — "Nothing is ever deleted by a sync" is no longer true
Proof: §3.5 (`:671`) replaces the list whole and an empty one empties it; D8 (`docs/DECISIONS.md:122`) has the same general sentence.
Fix: "No character is ever deleted by a sync", and a pointer to §3.5.

### 8. correctness · low · `docs/CONTRACT.md:707` — the reason given for raising the addon's version is wrong
Proof: an installed addon of the same version whose files differ is replaced as well (`install/mod.rs:283-288`, `Repaired`). The version matters for the other direction: with equal versions, an older copy of the app puts its older files back.
Fix: "raised, so that an older app leaves the newer addon alone".

### 9. direction · low · `docs/IDEAS.md:48` — an order that was the owner's to say is now stated as settled, by nobody
Proof: the old line read "Which comes first, this or the addon list, is the owner's to say"; the new one is "The addon list comes first (2026-12-24)", also `docs/HANDOFF.md:353`. The PR body does not list it.
Fix: name the owner if they said it; otherwise add it to "For the owner to choose".

### 10. weight · low · `.claude/agents` — the fleet pointer moves in a design it has nothing to do with
Proof: `518b074..2c2d27b` changes three files under `desk/`; the PR body gives no reason.
Fix: take it out, or one sentence why.

### 11. weight · low · `docs/DECISIONS.md:513` — what the page never shows is written in full twice
Proof: number, time, comparison, newer version, hiding: here and at `docs/CONTRACT.md:678-680`; the next change has to find both.
Fix: keep it in §3.5, which the hub builds from; D13 points there. About three lines.

**Ledger:** `seen Rule told at several sites — docs/CONTRACT.md:678`
**Follow-ups:** the hub's `docs/HANDOFF.md`, "What waits for the owner", still has the old order of the PC steps. Not from this diff, in a public repository: "the father's Deck" in `docs/HANDOFF.md:252`, `docs/DECISIONS.md:390` and `companion-app/README.md:311`. The diff itself adds no private detail, address, name or quotation.
