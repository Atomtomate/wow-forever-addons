Reviewed at `bb824ce`.

**Verdict:** not ready — the code and the contract are right; one missing test case, duplicated tests and the PR body's numbers remain, all small folds that need no second pass.

**Decisions:**
- `race_id` is optional in the file and the upload, version stays 1: recorded (`docs/CONTRACT.md` §1, §3.3; the owner's approval in §4).
- A known id outranks the token, whatever the token says: recorded (§4).
- An id whose race the class cannot have sets no race, and the token is not tried instead: recorded (§4, PR body).
- A read without a usable id keeps the old one: recorded (§1's general rule, PR body).
- The companions send 1 to 2147483648 and drop the rest; the hub accepts any whole number of 1 or more: recorded (§1, §3.3).
- Addon and companions are built before the hub, against the order in `.claude/agents.local.md` ("contract, then hub, then companion and addon"): recorded in `docs/HANDOFF.md`, harmless because old readers ignore an optional field.

**Measured:** 128 lines added outside the golden files, budget 150. Suites at this commit: busted 104 tests in 0.07 s, `go test -count=1 ./...` 1.7 s, the Rust core's tests under 1 s after the build. No time budget was stated. All nine CI checks are green, `companion-app/app` included.

### 1. correctness · medium · `addons/ForeverFriends/spec/core_spec.lua:107` — no test fails when a stale `race_id` survives a new one
Proof: with `Snapshot.lua:64` changed to `entry.race_id = entry.race_id or ns.usable(read.raceID, "id")`, all 104 tests still pass. Since the id outranks the token at the hub, a character deleted and made again under the same name with another race would show the old race for good.
Fix: give the old entry in this test `race_id = 5` (and reword its title). Checked in a scratch copy: the mutant then fails there and the real code passes.

### 2. weight · low · `companion/internal/savedvars/savedvars_test.go:185` — three tests repeat checks other tests already make
Proof: with `TestRaceIDReachesTheBody` deleted, four faults (field not read, fraction truncated, `omitempty` lost, tag renamed) still fail `TestCommittedVectorsAreCurrent` or `TestGolden`. In `companion/cmd/golden-coreb/read.go:173-174`, `Negative`, `Largest` and `TooLarge` repeat the `asInt` bounds that case `023-ints-and-defaults` pins, and `Zero` cannot fail (0 reads the same as left out). `snapshot_spec.lua:103` fails only where `core_spec.lua:32` does.
Fix: delete the Go test, those four entries (then `make golden`) and the Lua test: about 23 lines, and one place fewer to edit at the next optional field, which would copy the pattern.

### 3. weight · low · PR body, "Plan" and "Checked" — no size estimate, no measured lines, no suite times, and no word on the lighter process
Proof: `.claude/agents/CLAUDE.md`, "Plan before code": the PR body states "the measured lines added and each touched suite's wall time" beside the estimate. `.claude/agents.local.md` puts a format change in mode "large" (a plan from `impl-director`, read before code); this one had a paragraph, and the body does not say that was chosen.
Fix: two lines in the body: the budget of 150 with the numbers above, and that the brief took the small route for one additive field.

**Ledger:** `seen Test matrix repeating one check — companion/internal/savedvars/savedvars_test.go:185`

**What carried it:** `pr-review.md`'s "the behaviour this diff changed that no test would catch regressing": breaking `Snapshot.lua:64` on purpose and seeing 104 green tests is what found item 1.

Not checked: that the hub as deployed today ignores an unknown field (`docs/HANDOFF.md` says so, on the contract's rule); its repository is not open to this session.
