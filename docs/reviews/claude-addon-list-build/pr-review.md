Reviewed at `9f035f5`.
**Reviewer:** `pr-review`, fleet `933d8448d3b3646adecbdc8a435794f02e79e214`, as `git submodule status .claude/agents` prints it.
**Verdict:** not ready. The code matches §3.5 and the hub's `cleanAddons`, but the site's "What it sends" still says the list starts with 0.0.2 and nothing routes that before the tag, and the PR does not state its measured size and test time.
**Decisions:**
- The list ships in `app-v0.0.1`: recorded (D13 points 6 and 7, the owner).
- The Home announcement is dropped: recorded in D13 point 6. The hub's own record still plans it.
- A placeholder version is one with two `@` or more: recorded (§3.5).
- With several accounts, the newest file among those that have a list wins, and a tie goes to the earlier path: recorded (§3.5).
- §5 now says `seen` also picks the PC whose list is shown and names the in-game character: recorded (§5).
- The hub skips a name made only of blanks and counts skipped entries toward the 200: recorded (§3.5). This describes the merged hub.
- The addon's `## Version` goes to 0.2.0: recorded (§3.5 checklist).
- A new process rule in `CLAUDE.md` (no `pr-review.md` means no review): recorded only in the PR body. See finding 3.
- D10's quote of the owner is reworded and "father" becomes "a friend": the brief says this is on purpose.
**Measured:** about 241 lines of code against the 265 planned (−9%). About 349 lines of tests and test support against the 250 planned (+40%): spec 139, `wow.lua` 26, `read_tests` 70, `syncer_tests` 38, `addons.rs` tests 51, `wire.rs` test 25. Docs not counted. No test-time budget was planned. Measured here: all of busted 0.18 s, `cargo test -p forever-friends-core` 3.2 s with the build up to date. The PR body states none of these numbers.

### 1. Direction · medium · `docs/DECISIONS.md:542` — friends are told the list starts at 0.0.2, but 0.0.1 sends it, and no step fixes that before the tag
Proof: the new D13 point 6 line says "'What it sends' on the Companion page tells them before they install, so the gap is closed". The hub's page, at `wow-forever-hub` `src/views.js:675` (`a5961a2`), says "From version 0.0.2 of the program on: the name and version of each addon…". Its test, `test/companion-pages.test.js:154`, pins that wording. The hub's `docs/HANDOFF.md:46` still has an admin post the Home announcement "before `app-v0.0.2`". The owner's steps before the tag, `docs/HANDOFF.md:24-29`, mention neither.
Fix: add one line to step 3 of `docs/HANDOFF.md`, before the tag: change the hub's page (and its test) to 0.0.1 or drop the version, and drop the announcement from the hub's handoff. Or file the change in the hub and name it there.

### 2. Weight · medium · PR body — no measured size or test time, and tests run 40% over the plan with no reason given
Proof: D13 point 9 plans about 250 lines of tests. The diff adds about 349 (counted above). The PR body gives the number of tests and how many rules were broken on purpose, but no lines added against the estimate and no wall time per suite. D13 itself planned no test-time budget. An overrun past a quarter needs a stated reason in the PR.
Fix: state 241/265 code, 349/250 tests and the two wall times in the PR body, with the reason for the test overrun. Or trim the repeats, for example the three counts in `addonlist_spec.lua:105`, which all fail through the same `ns.usable` check.

### 3. Weight · low · `CLAUDE.md:37-40` — the fleet's "no reviewer, no review" rule is copied into the project's `CLAUDE.md`, and nothing asked for it
Proof: the fleet manual bumped in this same diff already says, in `.claude/agents/CLAUDE.md:155`, "Where `.claude/agents/pr-review.md` is missing, the session attaches the fleet's repository and runs `git submodule update --init .claude/agents`, or says it is blocked". The new sentence repeats it, so two copies will drift. It is also outside the brief (the addon list). The PR body lists it but gives no reason. Recurs: each fleet rule copied into `CLAUDE.md` adds another copy.
Fix: delete the three added lines. The existing pointer ("runs a definition through the manual's fallback") already leads to the rule, or move one pointer into `.claude/agents.local.md`. Net −3 lines.

**Ledger:** `seen Rule told at several sites — CLAUDE.md:37`
`+ Promise left behind in the other repository — a decision changes a fact (a version, a step) that the other party's user-facing text or handoff states, and no handoff line routes the change — docs/DECISIONS.md:542`

**Follow-ups:**
- `docs/reviews/companion-app-core-port-a/pr-direction-review-plan.md:57,67`, `docs/reviews/companion-app-core-port-b/doc-changes-needed.md:11` and `pr-direction-review.md:18,28,100` still say "the father" in this public repository, which this diff reworded elsewhere on purpose.
