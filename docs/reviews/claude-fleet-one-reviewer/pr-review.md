Reviewed at `0313369`.
**Verdict:** not ready — the reworded modes table makes small mode read as exempt from the
manual's size and test-time budgets, and the new returns dataset leaves four of its eleven
keys without defined values.
**Decisions:** the `.claude/returns/<PR>.jsonl` dataset (its keys, who writes it, when) —
silent: no entry in `docs/DECISIONS.md`, and the commit message does not mention it.
**Measured:** 16 lines added, 12 removed outside the pointer (28 changed, budget 45); no suite
touched.

Correctness: prose-only diff, no correctness angle. Architecture: prose-only diff, no
architecture angle.

### 1. weight · medium · `.claude/agents.local.md:88` — the budget rule is copied onto the large row only, so small mode reads as exempt
Proof: `.claude/agents/CLAUDE.md` ("Size and test time are budgets, set here and checked at
review") makes every plan's estimate the budget, and `pr-review.md`'s weight angle says "where
a plan past the tiny bar was owed, a missing estimate or measurement is itself a finding". The
small row (`:87`, "a paragraph from `impl-director`") covers one whole addon or Go package,
which is often past the manual's tiny bar ("one layer, a file or two"); with the parenthetical
only on `:88`, a session plans a small change with no estimate and every such PR draws a
finding. It also states a manual rule at a second site.
Fix: delete "(with a size and a test-time budget)"; the manual owns the rule. Net −1 clause.

### 2. direction · medium · `.claude/agents.local.md:81` — `source`, `kind`, `angle` and `rank` have no defined values
Proof: `:82` fixes the values of `checked` and `outcome` only. `pr-review.md`'s report ranks
findings "high|medium|low" while `rank` could equally be read as the ordinal position; `kind`
could be "friction note" or "friction"; `angle` has no value for a follow-up. Each fold
writes them its own way and the dataset cannot be counted across PRs, which is its only use.
Fix: one clause: `source` is the agent's name, `kind` is finding | follow-up | friction |
ledger, `angle` is `pr-review`'s angle or empty, `rank` is high | medium | low.

### 3. direction · low · `.claude/agents.local.md:79` — the dataset's reason is recorded nowhere
Proof: the fleet manual and its template (`.claude/agents/templates/agents.local.md`) name no
returns file; the commit message says only "reword what it makes false". A new record format
with no stated reader is a decision taken silently. It also keeps this PR outside
`CLAUDE.md`'s text-only merge exception (`.claude/agents.local.md`, a submodule pointer and a
new format are not "the record" as that exception defines it).
Fix: the PR body says who asked for the dataset and who reads it; the PR is marked ready for
the owner, not merged by the session.

**Follow-ups:** the overlay has no `## Anti-patterns of this project` section, which
`pr-review.md` step 1 reads and the fleet template provides ("leave empty to start");
add it empty in a later record-only PR.
