Reviewed at `29968156cc36bb90d24c40cd95a7a72d3d3e9f61`.
**Reviewer:** `pr-review`, fleet `368ecaf10bdbf53869343dc6dfeb6a0ab9b32cde`, as `git submodule status .claude/agents` prints it.
**Verdict:** not ready. The change's own commit puts a session link into this public repository, and two texts now contradict each other on who merges and when the PC checks happen.
**Decisions:** merging moves to `coordinator.md` "Merging", recorded (`CLAUDE.md:57-58`); the record-only pre-approval is kept under it, recorded (`CLAUDE.md:59-62`); rows 9 and 10 of "Verify in client" move to the first PC round, recorded (`docs/HANDOFF.md:25-27`); the SessionStart hook, recorded (template).
**Measured:** +36 / -13 in 5 files, tiny, no estimate owed; no suite touched.

Prose and config only. Correctness: the hook equals the template and is already verified. Architecture: no code, no angle.

### 1. Direction · medium · commit `2996815` — the `Claude-Session:` trailer puts a session link into this public repository
Proof: the same change adds `.claude/agents.local.md:66-67`, which says the links stay in the private repository: "Never copy them here." Squashed or merged as it is, the trailer lands on `main`. Sixteen earlier commits on `main` carry the same kind of trailer, so this is a standing practice and not a slip in this one change.
Fix: the caller decides whether trailers in this repository stop. If they do, merge this change with a message that has no trailer.

### 2. Direction · medium · `CLAUDE.md:8` — "the owner merges" contradicts lines 57-62 and `coordinator.md` "Merging"
Proof: line 8 says the hub's working style applies "(lightweight, decisions written down, the owner merges)". The hub's `CLAUDE.md` no longer says that. Lines 59-62 have the writing session merge record-only changes, and `coordinator.md` has the coordinator merge tiny work on an approved row.
Fix: drop "the owner merges" from line 8, or point it at line 57.

### 3. Direction · medium · `docs/HANDOFF.md:25-27` — two checks that belong to step 1 are listed under step 3, "After the site's update"
Proof: the bullet says rows 9 and 10 of "Verify in client" "go with step 1". Step 1 (lines 15-19) does not list them and ends "Row 9 is not in this round", which means row 9 of a different sheet. Line 8 still says the addon list's "checks on the PC are in step 3 below", which is now only true of row 12. Someone working through the steps in order misses rows 9 and 10.
Fix: list rows 9 and 10 of `addons/ForeverFriends/README.md` "Verify in client" in step 1, and correct line 8.

### 4. Direction · low · `CLAUDE.md:59-62` — the pre-approval's condition differs from the rule it now sits under
Proof: "merged by the session that wrote it once CI is green", but `coordinator.md` "Merging" requires "After `pr-review`, with each finding fixed or answered and the checks passing on the exact commit". A session writing a record-only pull request gets two conditions.
Fix: say whether record-only changes skip `pr-review`.

### 5. Direction · low · `.claude/agents.local.md:11,60` — the overlay does not cover three things the pointer brings
Proof: line 11 lists "hooks" as not taken, and `.claude/settings.json` now has one (from the fleet, not the tracker). Line 60 says "no roadmap", and `coordinator.md:9-10` wants the roadmap the overlay names. `coding/coding.md` puts business rules in "the directory's `CLAUDE.md`", while this repository keeps them in the addon READMEs and `docs/DECISIONS.md`.
Fix: one line for each in the overlay.

**Ledger:** `+ Overlay behind the fleet pointer — a pointer move brings a rule the overlay's own text now contradicts or leaves unanswered — .claude/agents.local.md:60`
