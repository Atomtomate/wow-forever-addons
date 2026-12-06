# pr-architecture-review: plan read, companion app piece 2 "core port A"

Plans held against `.claude/agents.local.md`, `CLAUDE.md`, the Go import graph (grep; no layering
script), the crate manifests, `Cargo.lock`, `docs/HANDOFF.md` pieces 3 and 9. A self
dev-dependency with a feature was probed in the scratchpad: it resolves and runs.

**Verdict:** the cut is sound: leaves (`wire`, `atomic_file`, private `jsonio`, `clock`) under
`config`, `hub`, `link`, no cycle, blocking API, every system touch behind a seam, goldens
living in the Rust tree with Go writing into it (the right direction for fixtures that
outlive Go), and the fake hub as a feature-gated in-process `Transport` in the core (better
than a socket server or a new workspace member the parallel session would also edit). Two
placements invent edges the Go reference does not have and that pieces 3 and 9 would inherit;
both fixes add a small leaf module.

### 1. The device key lives in `hub`, so `config` imports the network client
- **plan-backend.md:50-58, 64-65**: `DeviceKey` is defined in `hub`, `config::save_key(&DeviceKey)`
  / `load_key()` take and return it, and `KeySource`/`OsKeys` sit in `link`.
- **The crossing**: `config` → `hub::DeviceKey` (and `impl hub::SeqStore for Store`). In Go,
  `config` imports only `atomicfile`; the key type is the standard library's
  `ed25519.PrivateKey`, neutral to both (`config/config.go:110,119`, `hubapi/hubapi.go:58`).
  The port turns storage into a dependant of the HTTP client; piece 9's headless `setup`/`status`
  and piece 3's callers that only read config then reach through `hub` for a key type.
- **The rule**: `agents.local.md`, Go rules by analogy: packages "do not import each other in a
  cycle" and stay testable alone; Go's graph has no `config → hubapi` edge, and the key is not
  the client's fact: it is generated (`link`), stored (`config`) and used (`hub`).
- **The fix** (adds a module): a leaf `key` module holding `DeviceKey`, `from_seed`,
  `public_b64`, the PKCS#8 v1 PEM encode/decode and `KeySource` + `OsKeys`; `config`, `hub` and
  `link` import it. The one remaining `config → hub` edge is the nominal
  `impl hub::SeqStore for Store`, which Rust needs and Go's structural typing hid: keep it as one
  block in `config` importing only the trait and its error, said in the module doc.

### 2. The transport seam is housed inside `hub`, so the oracle imports the client module
- **plan-backend.md:63, 74-80, 94-96**: `Transport`, `Request`, `Response`, `TransportError` are
  in `hub`, the real impl is `hub::http`, and `fake_hub` "imports nothing from `hub`" while
  implementing `hub::Transport`.
- **The crossing**: `fake_hub` → `hub` (for the trait and its types), `hub::http` under `hub`;
  later `syncer` (piece 9) and the headless binary need the trait without the client's signing.
  The claimed independence of the fake hub's signature check is then a promise, not an import
  fact: it sits next to `hub::signing_string` one `use` away.
- **The rule**: a seam three parties implement or consume (real impl, fake hub, client) is owned
  by none of them; `agents.local.md`: "Clock, HTTP transport and file-system root reach it only
  through what the caller passes in", i.e. the transport is its own thing, like `clock`.
- **The fix** (adds a module): a leaf `transport` module (trait, `Request`, `Response`,
  `TransportError`, `MAX_ANSWER_BYTES` cap contract) with the ureq impl as `transport::ureq`;
  `hub` and `fake_hub` import `transport` + `wire`, and `fake_hub` never imports `hub`, so the
  oracle's independence is checkable by reading its `use` lines.

### 3. The real transport's placement is unsettled, and the fallback strands piece 9
- **plan-backend.md:17, 93, 190-202** vs **plan-director.md:75**: the director puts the real impl
  in the core "behind a default feature"; the backend plan lists only `fake-hub` in `[features]`
  (ureq, rustls, ring unconditional) and names as fallback for a `ring` failure on Windows "a
  `Transport` impl without TLS in the core plus the app supplying its own (reqwest)".
- **The crossing**: an app-supplied transport lives in `companion-app/app`, which the headless
  Deck program (piece 9, before pieces 4 and 5) cannot depend on (it pulls Tauri); it would need a
  second copy. Unconditional ureq also makes every core consumer, including test-only users of
  `fake-hub`, link TLS.
- **The rule**: `agents.local.md`: the core "also runs headless as a Linux user service on the
  Steam Deck (D10)"; the shared real impls belong where both callers reach them, the core.
- **The fix** (adds a feature): `http` default feature in `core/Cargo.toml` gating
  `transport::ureq` (ureq, rustls, ring, webpki-roots); any fallback impl is another core feature,
  never app code. `SystemClock`, `SystemSleeper`, `OsKeys` need only std/getrandom and stay
  ungated.

### 4. `clock` is a new shared seam the parallel session is not told about
- **plan-backend.md:29-36** and **plan-director.md:13-16**: only `atomic_file` is coordinated
  with the "core port B" session; `clock` (`Clock::now_unix() -> i64`, `Sleeper`, `format_utc`)
  is created in the same crate while that session ports `dataaddon.Write(..., now time.Time)`
  (`dataaddon/dataaddon.go:108`).
- **The crossing**: without agreement, B picks its own time type (e.g. `SystemTime`); piece 9's
  syncer, which drives both `link`/`app_log` and `dataaddon::write` from one `Now`
  (`syncer/syncer.go:43,49`), then converts between two representations.
- **The rule**: a placement the next module copies (fleet definition, item 6): one time seam per
  crate.
- **The fix**: send B the `clock` module's shape now, as for `atomic_file` (one message; B takes
  `now: i64` or `&dyn Clock` and uses `clock::format_utc`, or copies privately and drops on rebase).

### 5. Seam traits do not carry their thread bounds, so each caller restates them
- **plan-backend.md:47, 60-61, 64, 88-89**: `Logger` owns `Arc<dyn Clock + Send + Sync>`, `Client`
  and `link::Env<'a>` borrow `&dyn`, and "bound them `Send + Sync`" is left to the use sites.
- **The crossing**: Tauri's `spawn_blocking` needs `'static + Send`; the app keeps `Arc`s in managed
  state and builds `Client`/`Env` inside each closure, the headless loop does the same on a thread.
  That works, but only if every `dyn` use spells the bounds, and piece 9's syncer copies whichever
  spelling it meets first.
- **The rule**: on its own terms: the bound is a property of the seam, not of each holder.
- **The fix**: declare `Clock`, `Sleeper`, `Transport`, `SeqStore`, `KeySource` with
  `: Send + Sync` supertraits, and state in `lib.rs`-adjacent module docs that per-call values
  (`Client`, `Env`) borrow and long-lived holders (`Logger`, `Store`) are shared through `Arc`.

**Follow-ups**
- `companion-app/core/src/lib.rs:5` says the seams are "a closure or trait the app crate
  implements"; the plan puts the real impls in the core (finding 3). The record is
  `pr-direction-review`'s.
- `ed25519-dalek` with `default-features = false`: seeds arrive through `KeySource`, so its
  `rand_core` feature is not needed and `rand_core 0.6` need not join the lock's 0.10
  (plan-backend.md:189); footprint, for the specialist to confirm with `cargo tree`.
- Cancellation stops at `Sleeper` (plan-backend.md:233-235): piece 9's `systemctl stop` waits up to one transport timeout.
- `companion-app/app/src/platform.rs` and piece 3's core `platform`: two homes for OS code; piece 4 picks.

**What carried it**: following `SaveKey`'s key type into `companion/internal/config/config.go:110`
and the Go import graph: the `config → hub` edge exists only in the port.
