Reviewed at `a61fc33`, only `c8a169a..a61fc33`.

**Verdict:** not ready — the six fixes work on the plain way, but the owner's sheet now ends in "Too many tries", and §3.4 promises that a PC left on the site is replaced where it is not. Five small folds, at most one changed line of program; no second pass needed.

**Decisions:**
- One PC per name (§3.1), and the autostart off after a removal, also for a PC set up by hand: recorded in `docs/CONTRACT.md`, `docs/DECISIONS.md` (D9, 6) and, the second one, `docs/HANDOFF.md`.
- The sentence "remove it on your profile there" goes with the next question, not with the next success: half recorded (item 2).
- A link on a linked PC starts the loop afresh, so an outage it was counting and a wait after a 429 end: silent (item 5).

**Measured:** 40 lines added outside tests and docs, the limit is 40. The core's suite 0.27 s.

### 1. direction · medium · `companion-app/README.md:197` — followed as written, row C12 ends in "Too many tries from this network"
Proof: §3.4 counts every redemption as a link start, five per address in 15 minutes. The sheet says "Ten minutes" and presses Connect to the end in C8, twice in C9, in C10 and now twice in C12: the sixth is answered 429. Before this change C12 had one, so the sheet stayed at five. C13 is one more.
Fix: a sentence above the table: the site takes five connects in 15 minutes; at "Too many tries" wait and press again. Or take one repeat out of C9.

### 2. direction · low · `docs/CONTRACT.md:462`, `companion-app/app/src/desk.rs:167` — "once a new one has succeeded the hub has replaced that PC" is false for another account or another site
Proof: the hub deletes only the same member's PC. Real app: linked as Bo, Undo with `unlink` answering 503, then a link for Anna and That's me: the hub lists two PCs, Bo's too, and nothing tells the member. A wrong name is what Undo is for. The sentence also goes when the next question opens, so it stays away after a Cancel or a failure, when nothing was replaced.
Fix: text only, since dropping the code was asked for: "goes when the next link's question opens; a new link to the same member replaces that PC, one to another member or site leaves it there until it is removed". The comment in `desk.rs` the same, or shorter.

### 3. correctness · low · `companion-app/core/src/clock.rs:64` — no test fails when `reset` does nothing
Proof: with its body removed all of the core's tests pass. In the app the flag then stays set after the first link, and the loop syncs without a pause for as long as the app runs.
Fix: two lines in `cancelled_sleeper_returns_at_once`: `flag.reset();` and `assert_eq!(s.sleep(Duration::ZERO), Ok(()));`. Tried: passes here, fails with the body removed.

### 4. correctness · low · `companion-app/app/src/sync.rs:96` — while another companion holds the lock, a removal leaves the old message and the autostart
Proof: the headless program or the Go companion (same folder, same `run.lock`) hears the 401; the app then gets `Unlinked`, not `Removed`. Real app beside the headless program, PC removed on the hub, one press: a minute later the window says "This PC is already connected to ... as Anna" above "This PC is no longer linked to the site", and the autostart file is still there. The press also asks nobody in this state, against check 6's "sends its own hub a sync at once".
Fix: the condition becomes `stopped == Stopped::Removed || (stopped == Stopped::Unlinked && state(&app) == "elsewhere")`, no line more. Tried in the real app: the message and the autostart go, once. In check 6 add "unless another companion on this PC does the syncing".

### 5. correctness · low · `companion-app/app/src/link_in.rs:81` — a press on a linked PC loses the outage the loop was counting
Proof: §3.3: after two failed requests "every request carries it until one is answered". The count lives in the run that the flag ends. Fake hub, 503 for 200 s, run cancelled, hub back: the next sync has no `outage`; the same without the cancel carries it. It takes a press in the up to two minutes between the site's return and the next try.
Fix: no code within the limit; a sentence at check 6: "the loop starts afresh: an outage it was counting is not reported, and a wait after a 429 ends".

Architecture: no finding. Weight: no finding.

Not checked: Windows and macOS (the window coming to the front, the `Run` entry going, Task Manager); the real hub, its limit is taken from the contract; the Go companion in item 4 was read, not run; CI for this commit.
