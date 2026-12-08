Reviewed at `1d3af81` (PR #20, `git diff origin/main...HEAD`, base `dc3b8a1`).
**Verdict:** not ready. The case against a second code-matching step leaves out the planted-code direction, and three rules break against the real core, the hub and Tauri (findings 1 to 4).
**Decisions:** no second code match (§3.4, D9 6), recorded but argued on an incomplete threat model (finding 1). 600 s lifetime and one live code per member, recorded. New status 410, recorded. Redemption counts against §3.1's address limiter, recorded. Per-user scheme and never HKLM, recorded. Download from GitHub `releases/latest` with `--latest=false` elsewhere, recorded (the owner's "go ahead"). Typing kept as a fallback, open and recorded as proposed. Residual risk accepted: called "a choice" in §3.4, but the PR body gives it to the owner as a note, not a question.
**Measured:** +304/−1 in three docs. No plan estimate (a contract brief). No suite touched. Architecture angle: no code, so none. Correctness is read as protocol correctness, at the caller's request.

### 1. Correctness (protocol) · high · `docs/CONTRACT.md:387` — "What it proves" leaves out the planted code, and the first sync leaks before the name is shown
Proof: member A mints a code and sends B `foreverfriends://connect?…hub=<the real hub>&code=<A's>`. B's question shows the right origin, so B gets no warning. At `:445` the app installs, registers autostart and syncs before or with "as Anna". The first sync always carries every character (§3.3), so B's characters are already on A's profile. A leaked code (a shared screenshot, the `href` at `:509`, the command line) also lets a stranger's PC take the roster within 10 minutes. In §3.1, code matching blocks both. Here nothing does.
Fix: rewrite the bullet: the code is a bearer token and proves nothing about which PC presents it. After `link/status` says linked, show "Connected to <hub> as <member>. Is that you?" with [That's me] [Undo] (Undo sends `unlink`). Sync, install and autostart only after "That's me". Correct the risk paragraph at `:516`: a rogue hub can also send back B's own name. Ask the owner to accept the rest as a decision.

### 2. Correctness (protocol) · medium · `docs/CONTRACT.md:483` — "one at a time" and "a new mint kills the earlier code" (`:394`) together loop on 410
Proof: the question opens behind the browser. The member presses Connect this PC again, which kills code 1 and sends link 2. The app drops link 2 because a question is open, so Connect then sends dead code 1 and gets 410 ("press Connect this PC again"). The same thing happens on every try while the window stays hidden.
Fix: a second link for the **same** normalised origin replaces the held code and restarts the delay. Only a link for a different origin is dropped.

### 3. Correctness (protocol) · medium · `docs/CONTRACT.md:486` — "already linked" is not defined, so a PC removed on the site cannot connect again
Proof: the core counts a PC as linked when `cfg.linked() && !revoked` (`companion-app/core/src/service.rs:109`). After a 401, config keeps the hub and the device, and the window says "Connect it again" (`companion-app/app/src/view.rs:66`). If check 6 reads config, the PC refuses the button the window points to.
Fix: "already linked" means `is_linked`: a finished link the hub has not answered with 401. A revoked PC treats a link as a fresh install and drops its old key and device id when the link succeeds.

### 4. Correctness (protocol) · medium · `docs/CONTRACT.md:668` — §5.1 pins registry values and an uninstall rule that the stock Tauri tooling does not produce
Proof: the NSIS template and the deep-link plugin (`tauri-apps/tauri` `nsis/installer.nsi:439-443,593-596`, `plugins-workspace` `deep-link/src/lib.rs:280,288`) write `(Default)` = `URL:<identifier> protocol`. The uninstaller deletes the key **only if** its command names this install's exe. `:674` asks for `URL:Forever Friends` and an unconditional delete, which forces a custom NSIS hook for no gain. The app's own rewrite at start (the plugin's `register_all`) lets a stray copy, such as a dev build or a copy in Downloads, take the key over. The uninstaller then leaves that key in place.
Fix: state the values as the bundler writes them (`URL:<identifier> protocol`) and the conditional delete. Drop the app's own rewrite: the installer is the one writer, which also keeps §5's list short.

### 5. Correctness (security) · low · `docs/CONTRACT.md:453` — a launch with a link plus other arguments is accepted, though that is what a `"%1"` breakout looks like
Proof: check 1 reads the link and ignores the other arguments. The deep-link plugin itself accepts a deep link only when it is the **single** argument (`deep-link/src/lib.rs:212-218`). A quote that breaks out of `"%1"` produces exactly link + extra arguments.
Fix: "a launch whose only argument is a link is a link; a link alongside any other argument is refused and logged as refused".

### 6. Correctness (security) · low · `docs/CONTRACT.md:481` — the one-second delay counts from "on screen", not from the foreground
Proof: if the window opens unfocused or behind the browser, the second has passed by the time it comes to the front under the cursor. That brings back the click-through the delay exists to stop.
Fix: Connect is enabled one second after the window last became the foreground window, and the count restarts each time the window regains focus. Firefox's dialog delay works this way.

### 7. Correctness (hub fit) · low · `docs/CONTRACT.md:508` — the button rule and "opens the link" do not fit how the hub serves pages today
Proof: `PUBLIC_URL` may be empty, and the hub then builds its origin from `Host` (`wow-forever-hub/src/app.js:31,164`). `:376` forbids that origin, but `:508` only asks for "public origin is https". The site's CSP has `form-action 'self'` (`app.js:169`), and browsers apply it to redirects after a form POST, so a 303 to `foreverfriends:` is blocked.
Fix: show the button only when `PUBLIC_URL` is set and https, and write `new URL(PUBLIC_URL).origin`. The answer is a 200 page whose "Open Forever Friends" button is the link. Any automatic opening is done by inline script, never by a redirect.

### 8. Weight · low · `docs/CONTRACT.md:435` — two branches for states that will not arise
Proof: the §3.1 fallback on a 200 without `linked` serves "a hub that does not know this section". There is one hub, and the order is contract, then hub, then app (`agents.local.md`). Check 7 (`:490`) sends a best-effort `unlink` with a 5 s cap for a pending device that expires by itself within 10 minutes. Together that is two branches, a test row in the app checklist and about 8 contract lines.
Fix: treat a 200 without `"linked": true` as "the hub is not reachable". In check 7, forget the pending device without telling the hub.

### 9. Weight · low · `docs/DECISIONS.md:332` — the design is written three times, and the contract carries process wording that will go stale
Proof: D9 6 (`:332-348`) and `docs/HANDOFF.md:6-14` each restate the link shape, the hashing, the ten minutes, the app checks and `--latest=false`. `docs/CONTRACT.md:497-503` carries "proposed; the owner decides" and "the coordinator recommends", which will be wrong the day the owner answers.
Fix: D9 6 keeps the owner's words, the choice made and a pointer to §3.4/§5.1/§6. HANDOFF points to the checklists. The contract states the fallback as the design, and the open question lives only in D9 and HANDOFF. This saves about 15 lines.

### 10. Direction · low · `docs/CONTRACT.md:619` — §5's own lists are now incomplete
Proof: `:619` says that at linking only the PC's name and key go to the hub, but the code now goes too. `:637` lists what the app keeps outside the game folder and does not include the scheme key. The overlay's invariant says "and nothing else". `:683` says what crosses but sits in the registration subsection.
Fix: add "and, by §3.4, the one-time code" at `:619` and "the URL scheme of §5.1" at `:637`, then delete `:683-685`.

### 11. Direction · low · `docs/HANDOFF.md:25` — the note for the release session names only `headless-v*`
Proof: the `v*` job in `.github/workflows/release.yml` (`gh release create … --generate-notes`, no `--latest`) also becomes Latest, and its assets hold no installer. §6 `:702` covers it only as "any later one for an addon".
Fix: name both tags in HANDOFF and the PR body, or have §6 name the one tag that carries the installer.

**Ledger:** `seen Rule told at several sites — docs/DECISIONS.md:332`;
`+ Contract fights the framework default — a format pinned to a value the stock tool writes differently, which forces a custom hook — docs/CONTRACT.md:668`
**Follow-ups:** the hub's checklist (`:524`) should say that the codes table references `users` with `ON DELETE CASCADE`. A code whose device was removed must answer 410, not the idempotent 200. A lost answer followed by an app restart, or a retry after 600 s, leaves a linked device whose key no PC holds. Mention it on the profile ("never synced") or accept it.
**What carried it:** reading the stock Tauri NSIS template and deep-link plugin source, and the core's `is_linked`, beside the contract. Findings 3 to 5 come only from code that did not change.
