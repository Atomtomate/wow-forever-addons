# pr-direction-review: plan read, companion app piece 2 "core port A"

Read: brief, `plan-director.md`, `plan-backend.md` (session scratchpad), and the docs commit
`cb334b5` (`git diff main...HEAD`), against D7 to D10, `docs/CONTRACT.md`, `docs/HANDOFF.md`,
`docs/IDEAS.md`, `companion-app/README.md`, `.claude/agents.local.md`.

**Verdict:** Yes. The plan is piece 2 as `docs/HANDOFF.md` describes it, serves D9's
"proven byte for byte with golden files" and D10's "no Windows, window or tray" in the core, and
stays out of piece 3 (`platform`, config folder) and piece 9 (`syncer`, outage report). The
findings are records it would leave in the wrong place, one misreading of the contract, and
docs the D10 commit leaves stale or open.

### 1. Go/contract disagreements end up only in a pull request body
- **What** — Director §7 and backend §9.11 list four places where Go and `docs/CONTRACT.md`
  differ (413 in `Wait`, no 15-digit cap on `X-FF-Seq`, the device-name cut, adopting a lower
  sequence) and send them "for the PR body"; the Rust port then copies Go's side of each.
- **Where** — `plan-director.md` §7; `plan-backend.md` §9.11; `docs/CONTRACT.md` §3.1 step 4,
  §3.1 line 159, §3.2 line 199.
- **Why it matters** — after the merge, the Rust code and the contract disagree, and the only
  note of it is in a merged pull request's body. D7 already records the same failure ("found
  these narrowings recorded only in review files"). Once Go is removed in piece 5, nobody can
  tell whether the contract or the code is right.
- **Suggested resolution** — the session (contract changes are its job, not the specialist's)
  writes the four into `docs/HANDOFF.md` as "contract vs code, to settle", or amends
  `docs/CONTRACT.md` to say what Go does, wherever the hub agrees. Do it in this PR or a stacked
  docs PR, and give each a `// contract:` comment at the place in the Rust code.

### 2. The plan says the contract does not constrain the User-Agent; it does
- **What** — Backend §9.10: "else the PR body says it sends `ureq/x` and the contract does not
  constrain it". `docs/CONTRACT.md:129`: "Requests carry `User-Agent: ForeverFriendsCompanion/<version>`".
- **Where** — `plan-backend.md` §9.10; `docs/CONTRACT.md` §3 line 129.
- **Why it matters** — a PR body that says the contract is silent is a wrong record, and a
  caller that passes an empty UA would send something the contract does not list (§5's
  "only what is listed crosses").
- **Suggested resolution** — port as Go (the caller passes the UA, as `app.go:154` does), and say
  in the doc comment that callers must pass the contract's UA. Drop the "does not constrain"
  sentence. Related: §9.12 is already answered. The contract counts names in **bytes**
  (`docs/CONTRACT.md:297`, "at most 160 bytes ... 64"), so it agrees with Go and needs no listing.

### 3. Docs the D10 commit leaves stale
- **What** — D10 puts the Deck (Linux) first. Two docs still say otherwise.
  `companion-app/README.md:25`: "macOS and Linux installers. Windows first."
  `docs/IDEAS.md:27-35`: macOS and Linux are "next, right after version one", in "piece 6".
- **Where** — those two lines; D10; `docs/HANDOFF.md` piece 9.
- **Why it matters** — a reader opens the app's README or the backlog first. Both send them to
  Windows-first, and piece 9's Linux game detection looks like piece 6 built early.
- **Suggested resolution** — the session updates both in the docs commit. The README line can
  go with the specialist's three README lines, but the session words it. In `docs/IDEAS.md`,
  add a dated line that the Deck part (Linux, Proton detection, a user service) moved to
  piece 9 under D10, and that macOS and the Linux desktop stay in piece 6.

### 4. Piece 9 / D10 leave release questions unassigned now that 4 and 5 come after
- **What** — The new order puts piece 9 before 4 and 5. Several duties D9 tied to pieces 4, 5
  and 8 then have no owner on the Deck path:
  - naming the program's folders in `docs/CONTRACT.md` §5 before a release reaches members.
    On the Deck that means the `systemctl --user` unit and where the program copy lives.
  - D9's "first release that reaches friends waits for piece 8". The father is a member, and
    under D9 decision 6 only the owner was meant to type the address.
  - which piece builds the Linux release file.
  - D9's open point "autostart only once `linked`" (`docs/CONTRACT.md:181`), now for the unit.
  - D7 job 5 (the outage report). The brief put it in piece 2; the director moved it to
    `syncer`, which piece 9's "sync loop" implies but does not name.
- **Where** — `docs/HANDOFF.md` piece 9 and the D10 paragraph; `docs/DECISIONS.md` D10, D9
  decisions 4 and 6, D9 "Open points"; `docs/CONTRACT.md` §5.
- **Why it matters** — none of these is decided by this PR, but the commit re-orders the plan
  without marking them open. Piece 9 could then ship a unit file outside §5, or reach the
  father before the link exists, without anyone choosing that.
- **Suggested resolution** — add to `docs/HANDOFF.md` piece 9 an "open for the owner" list with
  these questions, and name D7 job 5 in piece 9's line. No code change in piece 2.

### 5. The cancellation note points at piece 4; piece 9 is now first
- **What** — Backend §9.9: a stop during a request waits at most the transport timeout,
  "called out for piece 4". Under D10, piece 9's `run` under `systemctl stop` meets it first.
- **Where** — `plan-backend.md` §9.9 and §10; `docs/HANDOFF.md` piece 9.
- **Why it matters** — a note sent to the wrong piece is lost.
- **Suggested resolution** — the PR body names pieces 9 and 4.

### 6. Golden fixtures outlive Go, but piece 5's line does not say so
- **What** — The goldens sit in `companion-app/core/tests/golden/` as "frozen fixtures" once Go is
  gone (director §5). The new rule in `.claude/agents.local.md` says goldens prove parity
  "until the Go program is removed". Piece 5's line removes `companion/` and `go.mod`. It does not
  mention the generator, `make golden` or the drift step in `ci.yml`.
- **Where** — `plan-director.md` §5; `.claude/agents.local.md` Rust rules; `docs/HANDOFF.md` piece 5.
- **Why it matters** — piece 5 deletes Go, and then `make golden` and the CI step break. Or
  the goldens are deleted with it, against the director's intent.
- **Suggested resolution** — add one clause to `docs/HANDOFF.md` piece 5: the goldens stay as
  frozen fixtures, and `make golden` plus the drift step go with Go.

### 7. A backlog item rides in the handoff
- **What** — `docs/HANDOFF.md:67-69` adds "splitting `docs/DECISIONS.md` ... as its own small
  piece", which has nothing to do with this piece.
- **Where** — `docs/HANDOFF.md:67`; `.claude/agents.local.md` ("What is out of scope: `docs/IDEAS.md`").
- **Why it matters** — small, but it makes the PR's docs commit about two things, and the
  backlog's home is `docs/IDEAS.md`.
- **Suggested resolution** — if the owner asked for it this session, keep it and quote them.
  Otherwise move it to `docs/IDEAS.md`.

## Decisions

- Large process, one specialist — recorded (session; director §0.1).
- `atomic_file` ported here; piece 3 uses it — recorded (session); needs telling piece 3.
- No cross test against the Go fake hub; golden exchanges instead — recorded (session).
- Writer matches Go's JSON HTML escaping; reader matches Go's case-insensitive, last-duplicate
  keys (ASCII only) — recorded (session; backend §9.3, residual listed).
- Config takes a folder; the per-OS location is piece 3's — recorded (session).
- Outage report is `syncer`'s (piece 9), not `hub`'s — recorded in plan only; silent in
  `docs/HANDOFF.md` (finding 4).
- Fake hub as in-process `Transport` behind feature `fake-hub` — recorded (backend §4).
- Blocking API; app via `spawn_blocking`, headless on a thread — recorded (backend §3).
- HTTP stack in the core: `ureq` + `rustls` with `ring`, **bundled `webpki-roots`**, no OS
  verifier — recorded in plan. Carry the trust-root choice and its reason (Deck without system
  certs) into the PR body as a decision. It also means roots refresh only with a new build,
  which bears on piece 7.
- Go's behaviour where it and the contract differ, ported as Go — recorded in plan only
  (finding 1).
- Goldens outlive `companion/` as frozen fixtures — recorded in plan only (finding 6).
- D10 and the re-ordered plan of pieces (9 before 4 and 5) — recorded (`docs/DECISIONS.md` D10,
  marked as coordinator's plan where not the owner's word).
- Piece 2 writes the Rust rules and `make` targets into `CLAUDE.md` / `agents.local.md` —
  recorded (`docs/HANDOFF.md` piece 1).

## Follow-ups

- `README.md:25-56` (the manual's file table and `make` list) does not mention
  `companion-app/`, `make rslint rstest` or, after this PR, `make golden`. This was stale
  before this PR.
- `clock` (`Clock`/`Sleeper`) is a second shared seam that piece 3 (`gamefind`, `instance`) may
  also invent. Tell the parallel session, as with `atomic_file`.
- Backend §9.6: "Go reading a Rust key is proved by a Go golden test that loads the committed
  `device.key`". That file is Go-written, so the test proves Go reads Go. This is for
  `pr-tech-review`.
