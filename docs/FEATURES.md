# Full features

A full feature is one the owner has named as such. It differs from an entry in `docs/IDEAS.md`
in one way: **it cannot be dropped or forgotten.** It leaves this file only as shipped, or by
the owner's explicit word, recorded here with the date. A session that plans work reads this
file beside `docs/HANDOFF.md`; a feature whose next piece has no session is said so in the
handoff, not left to memory.

Status words: **planned** (recorded, decisions open), **decided** (ready to build),
**building** (names the piece in flight), **shipped**.

## F1 — Who of us could use this item, in the tooltip

**Status: planned** (2026-12-06). Not started; the decisions below are the owner's.

The owner, 2026-12-06: "The addon should show in tooltips over items who could use this with
which character. This means: we need to build a database over what characters currently have
and what would be an immediate upgrade. We cannot show items that character could only use in
the far future or that do not give them any meaningful upgrade. For that reason it is not
trivial to build this out."

### What it is

Hovering an item anywhere in the game (bags, loot, a roll, a vendor, the auction house, a chat
link) adds at most a few lines: the members' characters for whom this item is an upgrade they
can equip **now**, best first. No line when there is nobody. It is a prompt to give something
to a friend, never a list of what someone lacks.

### The rule it stands on: silence over a wrong line

A tooltip that is wrong once is ignored for good. So a character is named only when all of
these hold, and when any of them cannot be told the character is left out:

1. **Usable now.** The character's class can equip this kind of item at their current level,
   and the item's required level is not above it. Nothing "in three levels".
2. **A real upgrade.** The item scores higher than what the character wears in that slot by a
   clear margin, on a small table of stat weights per class and role. For rings, trinkets and
   one-hand weapons the comparison is with the weaker of the two; an empty slot counts as
   nothing worn.
3. **Givable.** An item already bound to the player who hovers it is not shown.
4. **Known gear.** A character whose worn items the group's data does not hold is left out,
   not guessed.

### What has to exist first

- **The addon records what a character wears**: per slot the item and the stats the client
  reports for it, so nobody else's client has to look the item up. `docs/CONTRACT.md` §1.
- **Gear crosses the wire.** D8 says "no gold, play time, location, gear or chat". This feature
  needs gear, so it needs a decision that revises D8 for worn items, and nothing more of that
  list.
- **The hub stores worn items per character** and gives them to the companions; the companion
  writes them into the data addon (`docs/CONTRACT.md` §2 and §3), with a size limit, because the
  list is now many times larger than names and levels.
- **The role of a character** (tank, healer, damage) is what the member chose on the hub; it
  picks the weight table. Without one, the class's default.

### What is not known yet

All of it is to be read from the client's own files and then tried in the game, in the first
piece, before anything is built on it (`docs/RESEARCH.md` §6 has what was read so far):

- the tooltip hook for items in Forever, and whether an item's link or stats can be a secret
  value there, as unit names can;
- which call returns an item's stats, and whether it does for an item the client has not
  cached;
- what the client says about bound items and about which item kinds a class may equip at
  which level;
- how stale it may be: worn items reach the others only after the wearer logs out and the
  reader logs in or reloads. That is accepted; the tooltip shows no time.

### The pieces, in order

Contract first, then hub, then companion, then addon, as for everything that crosses the wire.

1. **Look and record**: answer the list above in the real client; the addon records worn items
   (contract §1). Nothing is shown yet.
2. **The judgement, alone**: the pure Lua that decides "upgrade now" from two items and a
   character, with its weight tables and tests. Tried first on the player's own characters,
   which needs no hub.
3. **Across the wire**: the D8 revision, the contract change, hub storage, the companion's
   upload and data addon.
4. **The tooltip line** for members' characters, and its "Verify in client" list.
5. **Tuning** with the group: the margin and the weights, from lines that were wrong.

### Decisions the owner has to take

Each with the coordinator's recommendation; none is taken.

| | Question | Recommendation |
|---|---|---|
| 1 | May worn items cross the wire (revises D8)? | Yes; the feature cannot exist otherwise. Worn items only. |
| 2 | How strict is "upgrade"? | Strict: weights per class and role, a clear margin, nothing shown when unsure. |
| 3 | How near is "now"? | Equippable at the character's current level, not one level later. |
| 4 | Items the hovering player cannot give away? | Not shown. |
| 5 | Whose characters? | Every member's, every character with known gear; at most three lines, then "and 2 more". |
