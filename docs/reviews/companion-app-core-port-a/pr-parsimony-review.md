# Parsimony review: PR #8, companion app piece 2 "core port A"

Range: `main...f4f9cc8` (`5600f87` base). Read: `companion-app/core/src/*`, `tests/common`, the Go
generator `companion/internal/golden/golden_test.go`, `Makefile`, `.github/workflows/*`. Golden
vectors skimmed only for what they pin. `docs/DECISIONS.md` D9 and the module headers of
`jsonio.rs`, `hub/origin.rs` and `hub.rs` read first.

**Verdict:** heavier than the work needs in one place and one family. The crate is otherwise
tight (seams are used, errors typed, little speculative API). The weight is three hand-ports of Go
standard-library behaviour to a precision no real file or hub answer exercises: `jsonio`'s read
half, `hub/origin.rs` and the PEM/DER code in `key.rs`, roughly 500 of the ~2,300 non-test lines.
Nine findings; the first is the one that compounds.

### 1. `jsonio`'s read half reproduces Go's decoder accidents; serde's derive does the real job

- **What** — `jsonio.rs:66-301` (`Node`, its `Visitor`, `fold`, `pick`, six typed accessors,
  `last_field`, `merged_object`, `is_json_number`, `Mismatch`/`ParseError`) plus the hand mapping
  they force on every reader: `config.rs:86-133,164-192` (`from_entries`, two `from_node`),
  `wire.rs:204-275` (`parse_roster_node`, `read_member`, `read_char`), `hub.rs:166-171,269-299,334-344` (`reduce`'s envelope, `conflict_seq`, `read_status`, `read_sync`, `read_link`) and
  `fake_hub.rs:Inner::link`. `Config`, `Pending`, `State` and the wire request types already
  derive `Deserialize` with `#[serde(default)]`, and only the golden tests use it.
- **What parity actually needs** — Go reads `config.json`, `state.json` and hub answers. Real
  inputs are files this program or Go wrote (exact-case keys, no duplicates, no nulls) and a hub
  that emits fixed lowercase keys. What a reader must keep: a wrong type is an error, a missing key
  is the zero value, unknown keys are ignored, truncated or trailing text is an error, a
  half-written file never counts as empty. serde with `#[serde(default)]` gives all five. What the
  hand-written tree adds is case-insensitive keys, last-duplicate-wins, "first type error wins even
  if a later duplicate is fine", object merging across duplicate keys, and `"23"` read as a number:
  inputs only a hand-editor or an attacker produces, and the module header already concedes four
  other differences (invalid UTF-8, two folded letters, big numbers, depth 128), so the line is
  not "full parity" but "where the session stopped". The write half (`escape`, `to_vec_*`, about 45
  lines) is argued for by the hashed and stored bytes and should stay.
- **Why it recurs** — yes. Piece 3 is porting five more packages in a parallel session; each JSON
  reader that follows the pattern needs its own `from_node` plus accessor calls, and piece 5 freezes
  the goldens, so each quirk vector becomes a promise to stay bug-compatible after Go is gone.
- **The smaller version** — read with `serde_json::from_slice::<Config>`; map errors to
  `ConfigError::Invalid`. For null tolerance on a scalar, one `fn null_default<'de, T: Default +
  Deserialize<'de>, D>(d: D)` (5 lines) with `deserialize_with` where Go accepted null. Hub answers
  get small private `#[derive(Deserialize, Default)]` structs. Roster: `members: Vec<serde_json::Value>`,
  then `from_value::<WireMember>(v).ok()` per entry and the existing bounds filter; that keeps "a bad
  entry is skipped, a bad shape fails the sync" unchanged. In the generator and `tests/golden_*.rs`,
  drop the case, duplicate and mixed-null vectors (about 50 of `config/load.json`, `wire/roster.json`,
  `hub/answers.json`) or mark them `"stricter": true`, which `origin.json` already does.
- **Net effect** — about 300 lines of Rust removed (jsonio read half 235, readers ~120 replaced by
  ~40 of structs, 6 jsonio tests ~45). One reading path instead of two; the next port adds a derive
  instead of an accessor chain.

### 2. `hub/origin.rs` hand-ports `net/url` for a form field a friend types once

- **What** — 210 lines (`parse_host`, `unescape` with `Mode::Host/Zone`, `valid_userinfo`,
  `escapes_valid`, `split_scheme`) to give 94 vectors the same error class as Go, including IPv6
  zone IDs (`[fe80::1%25eth0]`), `%`-escapes in hosts and userinfo validity.
- **The written argument** — the header says the `url` crate is out because it lowercases hosts and
  drops default ports, and "the golden table is the specification". The first reason concerns the
  output string only. Lowercasing a DNS name is harmless and `:443` is accepted either way. The
  second is circular: the table was generated from Go's answers to inputs chosen to probe `net/url`.
  The spec a member meets is about a dozen inputs: bare host, trailing slash, `http://localhost:3000`,
  a path, a typo.
- **Why it recurs** — it does not; one function. It is the largest single piece after finding 1.
- **The smaller version** — without a new crate: `split_once("://")` for the scheme, strip one
  trailing `/`, reject `/ ? # @` and whitespace or control bytes (`NotOnlyOrigin` or
  `NotAnAddress`), check `host[:port]` with a digit test, loopback via `IpAddr::parse` as now.
  About 45 lines. Vectors outside the realistic dozen become `"stricter"`.
- **Net effect** — about 150 lines. Needs the owner's nod because it replaces the argument in the
  header; say so in the PR body.

### 3. `key.rs` parses PEM and DER by hand to match `encoding/pem` leniency

- **What** — `key.rs` `pem_block`, `block_body`, `tlv`, `pkcs8_ed25519_seed`, `to_pem` and the two
  constants, about 115 lines, to accept leading junk lines, other labels, trailing bytes, a v2 key
  (8 of the 17 vectors in `key_load.json`) on a file only this program or Go ever writes.
- **Why it recurs** — it does not.
- **The smaller version** — `ed25519-dalek` with features `pkcs8` and `pem`:
  `SigningKey::from_pkcs8_pem` and `to_pkcs8_pem(LineEnding::LF)`. `Cargo.lock` already holds
  `pkcs8`, `der` and `spki` through the Tauri tree. Or, with no dependency, strip lines, base64-decode,
  `der.strip_prefix(&PKCS8_PREFIX)`, `try_into::<[u8; 32]>()`, 12 lines, the prefix constant kept. The
  `valid`, `valid_crlf`, `split_lines` and `no_trailing_newline` vectors still pass; the exotic ones
  become `"stricter"`.
- **Net effect** — about 100 lines; what a reader must hold shrinks from a PEM state machine and a
  DER walker to one prefix check.

### 4. Three copies of "post, bail if not OK, decode, else mark Unreachable"

- **What** — `hub.rs:230-242` (`link_status`), `:251-266` (`sync`), `:322-331` (`start_link`) differ
  only in the decoder and the default value.
- **Why it recurs** — only if the contract grows an endpoint; three sites today.
- **The smaller version** — `fn decode<T: Default>(mut a: Answer, read: impl FnOnce(&[u8]) ->
  Result<T, Option<String>>) -> (T, Answer)` carrying the `Err(Some(text))` replacement rule that
  `read_sync` has; `read_status` and `read_link` return `Err(None)` for `None`. After finding 1 the
  readers are one `from_slice` each and this is smaller still.
- **Net effect** — about 15 lines; the OK-path rule lives once.

### 5. The signing string is built twice, with a per-byte hex loop

- **What** — `hub.rs:102-109` and `fake_hub.rs` (`Inner::verify`) each build `FF1\n…\n<sha256 hex>`.
  The hex in both is a `format!` per byte; `format!("{sum:x}")` on the `sha2` output does it.
- **Why it recurs** — no. It is the one definition of the §3.2 string, and `hub/signing.json` pins it.
- **The smaller version** — `verify` calls `crate::hub::signing_string("POST", path, id, seq, req.body)`;
  `signing_string` uses `{sum:x}`.
- **Net effect** — about 8 lines and one place to change if §3.2 does.

### 6. `make_dirs` is written twice behind `cfg(unix)` pairs

- **What** — `atomic_file.rs:42-50` and `app_log.rs` `make_dirs`: the same 8-line unix/other pair, the
  second with the mode fixed at `0o700`.
- **Why it recurs** — yes: piece 3 (`savedvars`, `dataaddon`, `install`, `instance`) writes folders too,
  and `agents.local.md` says OS-specific code sits behind one small function.
- **The smaller version** — `pub(crate) fn make_dirs(dir, mode)` in `atomic_file.rs`; `app_log` calls it.
  `open` differs (append vs truncate) and stays.
- **Net effect** — about 8 lines now; stops the pair being copied a third time.

### 7. Checks that cannot fire in the write path

- **What** — `ConfigError::Encode`, `WireError::Json`, their `map_err` sites (`config.rs:211`,
  `wire.rs:198`, `hub.rs:191-194`, `hub.rs:310-317`), `jsonio.rs:38` (`String::from_utf8` on serde_json's
  own output, "not UTF-8") and `quote`'s `unwrap_or_else(|_| "\"\"")`. The values serialised are
  structs of `String`, `i64`, `Vec` and `BTreeMap<String, String>`, which serde_json cannot fail on.
- **Why it recurs** — mildly: each new body type copies the arms.
- **The smaller version** — `#[error(transparent)] Json(#[from] serde_json::Error)` on the two enums
  and `?` at the sites; drop the UTF-8 re-check and the `quote` fallback.
- **Net effect** — about 12 lines and two error strings nobody can ever see.

### 8. CI: core crate tested three times on Linux, and a redundant `git diff`

- **What** — `companion-app.yml`: the `check` job's "Core crate alone" step (`cargo test -p
  forever-friends-core`) is now exactly the Ubuntu leg of the new `core` job, and `cargo test
  --workspace` runs it a third time. `ci.yml`: `git diff --exit-code -- …` after `make golden` is
  covered by `test -z "$(git status --porcelain -- …)"`, which sees modified and new files; the
  comment above it says the opposite of why both are there.
- **Why it recurs** — the `core` job is the template for piece 3's checks; the copied cache block now
  appears four times in the file (the diff extends it, not creates it).
- **The smaller version** — delete the "Core crate alone" step and its comment (the `core` job's Linux leg
  is the no-GUI proof); delete the `git diff` line and fix the comment.
- **Net effect** — 4 lines and one 2 to 3 minute step per run.

### 9. Generator crosses 22 bodies with 15 statuses for `unlink` (generated output, noted only)

- **What** — `golden_test.go:hubAnswers` loops `statuses × bodies`: 330 of the 381 cases in
  `hub/answers.json` (78 KB). Body reading and status mapping meet in one rule (`200 && ok`), so
  the product tests nothing the two lists do not.
- **Why it recurs** — it does not; it sets the shape piece 3's generators copy.
- **The smaller version** — all bodies at 200 and at 400, then all statuses with two bodies
  (`{"ok":true}`, `not json`): about 70 cases.
- **Net effect** — about 260 vector cases and ~60 KB less to regenerate, diff and read.

**Follow-ups**
- `transport.rs` `Request::header` and `path()` are public API used only by `fake_hub`; make them `pub(crate)` when the feature gate allows.

**What carried it** — the "Known residual differences" paragraph in the `jsonio.rs` header: it shows the parity line was already drawn short of Go, which is what made finding 1 a question of where to draw it rather than whether.
