# Full features

A full feature is one the owner has named as such. It differs from an entry in `docs/IDEAS.md`
in one way: **it cannot be dropped or forgotten.** It leaves this file only as shipped, or by
the owner's explicit word, recorded here with the date. A session that plans work reads this
file beside `docs/HANDOFF.md`; a feature whose next piece has no session is said so in the
handoff, not left to memory.

Status words: **planned** (recorded, decisions open), **decided** (ready to build),
**building** (names the piece in flight), **shipped**.

## F1 — Who of us could use this item, in the tooltip

**Status: planned** (2026-12-06). Nothing is built. Only step 1 below is planned.

The owner, 2026-12-06: "The addon should show in tooltips over items who could use this with
which character. This means: we need to build a database over what characters currently have
and what would be an immediate upgrade. We cannot show items that character could only use in
the far future or that do not give them any meaningful upgrade. For that reason it is not
trivial to build this out."

### What is settled

- **The line in the tooltip**: hovering an item names the members' characters who could use it.
- **"Use" is more than wearing it.** Reagents count: an item a character needs for a
  profession. The first draft of this plan covered equipment only and the owner corrected it
  the same day ("you completely forgot about reagents"). What else counts as use (recipes,
  consumables, quest items) has not been asked; it is asked, not assumed.
- **Everyone**: every member, every character.
- **Not the far future, and not a marginal gain.** Both are the owner's words above. Where the
  lines are is not settled, on purpose: see the next section.
- **What a character has may cross the wire**: D8, revised 2026-12-06.
- **Two sources for what a character has** (the owner, 2026-12-06): Blizzard's web API gives
  the rough picture for a member who logs in with Battle.net on the hub; the addon fills in the
  rest, and gives everything for a member who does not want to log in there. Neither is
  required of anyone.
- **Forever has no realms or servers; it uses layers** (the owner, 2026-12-06). A character
  has a first name and a surname. What does exist per character is the type (PvE, PvP, RP) and
  the side (Alliance, Horde).

### How this is built: not in one shot

The first draft fixed the upgrade rule, the meaning of "now", stat weights and a display limit
before a single item had been looked at. The owner, 2026-12-06: "this is not something we can
hardcode a priori" and "there is NO WAY we can get close to a reasonable product with this
approach." So:

- **Data first, rules from the data.** No rule about what is an upgrade, or how near "now" is,
  is written until real characters' data can be looked at.
- **One step is planned at a time.** A step ends with something the owner looks at; the next
  step is planned from what that showed, with the owner, and written here then.
- **Rules must be cheap to change.** Whatever decides a line is expected to be wrong at first
  and changed often; where it lives is chosen for that, when that step comes.

### Step 1: what can we know

The only step planned. It answers questions and shows data; it shows nothing in a tooltip.

1. In the real client, find out what an addon is told about: the items a character wears and
   their stats; the items in bags and bank, if anything; professions, their rank and the
   recipes a character knows; for a hovered item, what kind it is, who can equip it, and
   whether and for what it is a reagent. And which of these can be a secret value
   (`docs/RESEARCH.md` §6 has what was read so far; none of it is tried).
2. Record what turned out to be readable for the owner's own characters, in the addon's file
   only. Nothing is sent anywhere yet.
3. Put that data in front of the owner in a form a person can read.

4. Ask Blizzard's web API for the owner's own characters and what they wear, and write down
   what comes back and what does not. Community notes say a Forever section exists
   (`profile-forever-{region}`), with characters addressed by name and surname; Blizzard has
   not documented it and the reports disagree, so nothing is built on it before this probe.
   Bags are not expected there, professions are unconfirmed.
   **Done 2026-12-06** (`docs/RESEARCH.md` §9): the API answers for Forever with worn items
   and their stats, professions with known recipes, and recipes with their reagents; no bags;
   one of the owner's two characters was not found, reason open.

Then stop. Step 2 is planned from what the data looks like.

### Open, for later steps

Not decided, and not to be decided ahead of the data: what makes an item an upgrade; how near
"now" is; whether an item the player cannot give away is shown; how a reagent is matched to a
character (by profession, by rank, by known recipe); how many lines a tooltip may carry; how
stale the data may be.
