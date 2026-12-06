# pr-architecture-review: companion app piece 2 "core port A" (PR #8)

Diff `main...HEAD` at `f4f9cc8` (base `5600f87`), held against `.claude/agents.local.md`,
`CLAUDE.md`, the earlier plan read (`pr-architecture-review-plan.md`) and the Go import graph. No
layering script exists; the graph below is from every `use crate::` / `super::` line in
`companion-app/core/src`, each followed into its defining file. Golden vectors skimmed only.

**Verdict:** the structure is right and the plan read was folded in full. The core graph is a
DAG with leaves `atomic_file`, `clock`, `key`, private `jsonio`, `wire` (→ `jsonio`) and
`transport` (→ `wire` for the cap); above them `app_log` → `clock`, `hub` → `key`, `transport`,
`wire`, `jsonio`, `config` → `atomic_file`, `key`, `jsonio` and the one nominal
`hub::{SeqStore, SeqError}` edge (stated in `config.rs:11-12`), and `link` on top. `config` no
longer imports anything of the client but that trait; `fake_hub.rs:12-13` imports only `jsonio`
and `transport`, never `hub` or `key`, so the oracle's independent signature check is an import
fact. `http` is the default feature gating `transport::ureq` (ureq, rustls) and
`--no-default-features` builds; `fake-hub` gates the module and `jsonio::quote`;
`http_loopback.rs` is `cfg(feature = "http")`; the workspace uses resolver 3, so the self
dev-dependency's `fake-hub` does not leak into the app's normal build. Every seam trait
(`Clock`, `Sleeper`, `Transport`, `SeqStore`, `KeySource`) carries `Send + Sync`, and the Arc/borrow
rule is in `lib.rs:12-17` and repeated where it binds (`app_log.rs:4`, `transport.rs:20-21`).
The golden generator is a Go test package (`companion/internal/golden`) writing into the Rust
tree, the Rust side resolving through `CARGO_MANIFEST_DIR`; `go test ./...` compares and
`make golden` writes; the drift step sits in `ci.yml`, which has no path filter, so a hand edit
of a vector cannot slip past it; the core job runs on all three systems without GUI libraries.
Plan finding 4 (`clock` told to port B) is a coordination step, not code; see Follow-ups. One
placement finding.

### 1. The seam fakes stay test-private while the fake hub is exported, so later crates rebuild them
- **`companion-app/core/tests/common/mod.rs:78-190`**, against **`companion-app/core/src/fake_hub.rs`**
  and `core/Cargo.toml:13` ("for tests of this and later crates"): `FakeClock`, `StepClock`,
  `FakeSleeper`, `FixedKeys` and `MemSeq` are integration-test helpers no other crate can reach,
  while the hub they run against is exported behind `fake-hub`.
- **The crossing**: a test in another crate (piece 9's headless program, which `docs/HANDOFF.md:54-62`
  makes "a small headless program on the core" with its own sync loop; piece 4's app) gets
  `fake_hub::FakeHub` from the core but must implement `clock::Clock`, `clock::Sleeper`,
  `key::KeySource` and `hub::SeqStore` again to drive `link::Env` or `hub::Client` against it.
  Every such copy re-decides how a fake sleeper advances a fake clock, the rule
  `plan-director.md` §4 set once ("a fake that advances the fake clock; nothing sleeps").
- **The rule**: a placement the next feature copies (fleet definition, item 6); the plan placed
  the fake hub in the core precisely so later crates do not re-make test doubles of a seam this
  crate owns, and the doubles of the other four seams are the same kind of thing.
- **The fix** (moves code, adds a module): put the seam doubles next to `FakeHub` behind the same
  feature (one `fakes` module, or `fake_hub` renamed to cover both), leaving the golden readers,
  `Scripted`/`OneShot` and `Fixture` in `tests/common`; or, if piece 9's loop is to live in the
  core so only its thin binary sits outside, say so in `fake_hub.rs`'s module doc instead.

**Follow-ups**
- Plan finding 4 / direction plan follow-up: nothing in the diff or `docs/HANDOFF.md` records that
  the port B session was given `clock`'s shape (`Clock::now_unix() -> i64`, `clock::format_utc`);
  confirm it was sent before B's branch lands, or B's `dataaddon::write` picks another time type.
- `fake_hub.rs:197-206` reads link requests with the crate's own `jsonio` reader (and line 275
  with plain `serde_json`): the oracle shares the client's Go-emulating decoder, so a leniency in
  `jsonio` is accepted on both sides. Whether that matters is `pr-tech-review`'s.

**What carried it**: following `link::Env`'s four `&dyn` seams into `tests/common/mod.rs` and
asking who else must build them, after `HANDOFF.md` piece 9 placed a second consumer outside the
crate.
