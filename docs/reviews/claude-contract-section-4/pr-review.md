Reviewed at `2a7c6ee`.
**Verdict:** not ready — rules A, B and C are each stated and testable, but the `realm` bullet gained an exception nobody asked for, which contradicts the sentence it introduces.
**Decisions:**
- A, professions replaced only by a list naming one of the table: recorded (§4, dated).
- B, plain name, then name and `realm` joined; the game's spelling; the joined form keeps the typed name: recorded (§4, dated).
- The first-created tie-break now applies within one form: recorded, and named in the PR body; B needs it.
- C, the profile's main role cleared when the game's class cannot have it: recorded (§4, dated).
- Two characters of one name count as two when typed with their realms: **silent** (finding 1).
**Measured:** 32 changed lines (23 added, 9 removed) against at most 40. No suite touched. The hub's code was not readable from here, so nothing was checked against it.

Correctness and architecture: a prose-only diff has neither angle.

### 1. direction · medium · `docs/CONTRACT.md:606` — "unless the member typed them there with their realms" is a new rule, and it contradicts the `same name` rule after the colon
Proof: the site has `Fel Alarm` and `Fel Storm`; one upload holds Fel/Alarm and Fel/Storm. The "unless" says they are two characters; the rest of the sentence ignores one as `same name`. A hub author cannot tell which to test. Neither A, B nor C asks for the exception, and the PR body does not mention it.
Fix: "`realm` is read for the match and not stored. Of several entries with one name in one upload, whatever their realms, the one with the newest `seen` is used and the others are ignored with the reason `same name`."

### 2. direction · medium · `docs/CONTRACT.md:622` — the reason given for A does not support it, and the brief's second reason, which does, is missing
Proof: "always records weapon skills and languages, so a list without a profession is no sign that the character has none" does not follow; a full list without a profession would be such a sign. It fails as one because the game may report a profession under an id the table lacks (open: §4's "Only the game can still show", README item 4). Without that, the rule reads like a bug to undo.
Fix: "(2026-12-23: the list always carries weapon skills and languages, so it is never empty, and the game may report a profession under an id the table lacks, so a list that names none does not prove the character has none)".

### 3. direction · low · `companion/internal/wire/wire.go:35`, `companion-app/core/src/wire.rs:63` — two code comments state the rule A replaces
Proof: both say the hub replaces the professions "with whatever a present `skills` holds, an empty list included". The code stays right; only the comments are now false.
Fix: in both, end the sentence at "usable line" and add "(`docs/CONTRACT.md` §4)". If this PR stays documents only, file it for the next companion change.

### 4. direction · low · `docs/HANDOFF.md:17` — "the first run of the real hub against the real companion" contradicts the same file
Proof: `docs/HANDOFF.md`, "Proved here", records an end-to-end run with "the real hub on loopback, the real companion binary" from 2026-11-13. The PR body does not say "first".
Fix: "a run of the real hub against the real companion on 2026-12-23 changed three rules".

### 5. direction · low · `docs/CONTRACT.md:70` (§1, "The `realm` field") — §1 still says "The hub matches a member's characters by name"
Proof: after B the hub also matches by name and `realm`. The sentence's conclusion (a placeholder realm is worth more than none) still holds, so this is incomplete, not harmful.
Fix: "The hub matches by name first (§4), so …". It is outside section 4, which the brief set as the limit: the caller decides whether it goes here or later.

**Ledger:** `seen Rule told at several sites — companion/internal/wire/wire.go:35, companion-app/core/src/wire.rs:63`

**Follow-ups**
- For the owner, about B as asked, not about this text: "the plain name wins" can strand a typed character. The site has `Fel Alarm`; Fel/Storm syncs first, matches nothing and is added as `Fel`; from then on Fel/Alarm matches `Fel` and overwrites it, and `Fel Alarm` is never updated again. It needs one member with two characters of one first name. Leaning: accept it.
