# pr-direction-review: companion app piece 2 "core port A" (PR #8)

Range `main...HEAD` (`5600f87...f4f9cc8`), held against D7 to D10, `docs/CONTRACT.md`,
`docs/HANDOFF.md`, `docs/IDEAS.md`, `.claude/agents.local.md`. Generated goldens skimmed.
`scripts/check_docs.py` does not exist in this repository; the mechanical half was not run.

**Verdict:** Yes. The code is piece 2 as `docs/HANDOFF.md:30-33` now describes it. It is a crate
with no Tauri dependency and no OS-specific code. Clock, transport, key source and folder are
passed in, so the core serves D10's headless Deck service. The goldens back D9's "byte for byte".
Nothing from piece 3 (savedvars, gamefind, install, instance, platform) or piece 9 (sync loop,
outage report, CLI, unit) is built. `LOCK_FILE` and `STOP_FILE` are only Go's file names, and
`wire::Outage` is only the contract's shape. No format changes, and `docs/CONTRACT.md` is untouched.

What the plan read raised and the diff has already folded:
- The User-Agent is passed by the caller, and the doc comments name the contract's value
  (`hub.rs:7-8`, `transport.rs:13-14`). Plan finding 2.
- The four Go/contract differences carry `contract:` notes at the code (`hub.rs:13-16`, `:36`,
  `link.rs:8-11`). The HANDOFF half of plan finding 1 is a known follow-up.
- The cancellation note names piece 9's `systemctl stop` and the app's Quit (`transport.rs:15-16`).
  Plan finding 5.

Plan findings 3, 4 and 6 are known follow-ups and are not repeated here. Plan finding 7 is not
folded (finding 4 below).

### 1. Bundled trust roots and the deprecated `ring` provider are not handed to piece 7
- **What** — The transport bundles `webpki-roots` and uses `rustls`'s `ring` provider. Upstream
  deprecated that provider in 0.23.48 (`transport/ureq.rs:1-2,38-42`, `core/Cargo.toml:11,20,25`).
  The code records the choice. What it means for the future is recorded nowhere: CA roots change
  only with a new build, and the provider may be removed in a later rustls. The PR body, where
  the plan said the trust-root choice would go, is still the draft placeholder.
- **Where** — `companion-app/core/src/transport/ureq.rs`; `docs/HANDOFF.md:47` (piece 7, Updates);
  D9 decision 2.
- **Why it matters** — On the Deck, a member who never updates keeps a frozen trust store. A
  hub certificate from a new CA, or a rustls bump that drops `ring`, would then fail without
  anyone having chosen it. Piece 7 is where that risk gets answered, and right now it does not
  know about it.
- **Suggested resolution** — The PR body's crate list (CLAUDE.md: crates named for the owner)
  names the bundled roots and `ring`, with their reasons. Add one clause to `docs/HANDOFF.md`
  piece 7: "updates also refresh the bundled CA roots; re-check `ring` versus `aws-lc-rs` on
  each rustls bump".

### 2. The crate rule that chose `ring` lives only in an ephemeral brief
- **What** — `transport/ureq.rs:40` justifies `ring` with "(the brief: no toolchain beyond
  Tauri's)". That rule sits only in the session's scratchpad brief, together with "few crates,
  rustls, blocking over an async runtime". The new Rust rules in `.claude/agents.local.md:39-48`
  do not carry it.
- **Where** — `companion-app/core/src/transport/ureq.rs:40`; `.claude/agents.local.md:39-48`;
  `CLAUDE.md` ("The companion has no 'standard library only' rule (D9)").
- **Why it matters** — Pieces 3 and 9 run in parallel or come next. Under CLAUDE.md they start
  from the repository, not from this brief. The comment cites an authority no reader can open,
  and the next specialist could add an `aws-lc-rs` or `tokio` crate that this piece avoided on
  purpose.
- **Suggested resolution** — Add one bullet to the Rust rules in `.claude/agents.local.md`: no
  crate that needs a C toolchain beyond Tauri's, rustls without a system TLS library, blocking
  core. Point the comment at that bullet. The session writes the bullet; it is direction.

### 3. `docs/HANDOFF.md` still names macOS and Linux as the next work
- **What** — `docs/HANDOFF.md:137-139`, "First steps for the next session", step 4, says the
  next work is "**macOS and Linux** ... and the addon list". Under D10 the next work is the Deck
  (piece 9). This is the same staleness as the known `companion-app/README.md` and
  `docs/IDEAS.md` follow-up, one file further.
- **Where** — `docs/HANDOFF.md:137-139`, against `docs/DECISIONS.md` D10 and `docs/HANDOFF.md:54-68`.
- **Why it matters** — It is the first numbered list a fresh session acts on.
- **Suggested resolution** — Fold it with the known "Windows first" fix. The session replaces
  HANDOFF on close anyway, so the replacement must not carry step 4 over.

### 4. Plan finding 7 is unanswered: the `docs/DECISIONS.md` split rides in the handoff
- **What** — `docs/HANDOFF.md:67-69` still adds the split of `docs/DECISIONS.md` into
  `docs/decisions/`. Nothing quotes an owner's request for it, and it is not in the brief's list
  of known follow-ups.
- **Where** — `docs/HANDOFF.md:67`; `.claude/agents.local.md` ("What is out of scope: `docs/IDEAS.md`").
- **Why it matters** — The PR's docs commit is about two things, and the backlog item sits
  outside the backlog.
- **Suggested resolution** — Quote the owner if they asked for it. Otherwise move it to
  `docs/IDEAS.md`.

## Decisions

- One specialist, large mode: recorded (session brief, director plan).
- Fake hub as an in-process `Transport` behind feature `fake-hub`, not a socket server:
  recorded (`core/Cargo.toml:13-14`, `transport.rs:3-6`).
- No cross test against the Go fake hub; golden exchanges recorded from Go instead: recorded
  (session); goes in the PR body.
- Go's JSON HTML escaping matched; origin parsing follows Go, stricter where it differs:
  recorded (`hub/origin.rs:1-8`).
- `atomic_file` and `clock` ported here as shared seams for piece 3: recorded (session); the
  parallel session must be told about `clock` too.
- Config takes a folder; the per-OS location is piece 3's: recorded (`config.rs:4-6`).
- Blocking API, called from `spawn_blocking` or a thread: recorded (`lib.rs:10-11`).
- `http` default feature: `ureq` with `rustls`, `ring` provider, **bundled webpki roots**:
  recorded in code; what follows from it is silent (finding 1).
- `ring` over `aws-lc-rs` because of the toolchain rule: recorded in code, rule only in the
  brief (finding 2).
- The real transport honours `HTTPS_PROXY` from the environment, as Go did: recorded
  (`transport/ureq.rs:27-28`).
- The transport sends no headers of its own (no Accept, Accept-Encoding or default UA, which
  Go's client added): recorded (`transport.rs:13-14`).
- Go's side taken in the four Go/contract differences: recorded in code
  (`hub.rs:13-16,36`, `link.rs:8-11`); HANDOFF is a known follow-up.
- Goldens committed, `make golden`, CI drift step on Linux: recorded (`Makefile`, `ci.yml`,
  `companion-app/README.md`); what happens to them in piece 5 is a known follow-up.
- `allow-unwrap-in-tests` / `allow-expect-in-tests` in `companion-app/clippy.toml`: recorded,
  and matches the "no `unwrap` outside tests" rule.
- D10 and the re-ordered plan of pieces: recorded (`docs/DECISIONS.md` D10, `docs/HANDOFF.md`).

## Follow-ups

- `transport/ureq.rs:38-39` says "the hub's TLS terminator falls back to X25519". That is a
  claim about the server, checked nowhere in `docs/RESEARCH.md`. It is harmless if wrong (rustls
  `ring` offers X25519), but it reads like a fact.
- The root `README.md` manual still omits `companion-app/`, `make rslint rstest` and now
  `make golden`. This was stale before this PR and is carried over from the plan read.

## What carried it

The plan read on disk. With it, the review could check what was already folded, find the three
folds at the code, and spend its reading on what the code added beyond the plan: the transport's
crate choices.
