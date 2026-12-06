**Verdict:** One parity bug that can stop syncing and linking for good, plus test gaps. Reviewed
`main...f4f9cc8`, then `b64c598`, which was pushed during the review. At `f4f9cc8` the committed
`hub/origin.json` came from Go 1.24.7. CI's Go 1.24.13 refuses `https://[hub]`, so
`go test ./companion/internal/golden` fails there (confirmed with `GOTOOLCHAIN=go1.24.13`). The
zone split also used `rfind`. `b64c598` fixes both, but finding 2 is still open. Core tests (68)
and `go test ./companion/...` pass at `b64c598`.

### 1. A lone UTF-16 surrogate escape anywhere in a hub answer makes the request Unreachable, where Go accepts it

- **file:line** `companion-app/core/src/jsonio.rs:82` (`parse`). It hands the text to
  `serde_json::from_str::<Node>`, which rejects `\ud800`–`\udfff` escapes that are not part of a
  pair. Go's `encoding/json` decodes each one as U+FFFD. This difference is not on the module's
  list of known residual differences.
- **Failure:** the hub (Node, `JSON.stringify`) writes a member name cut in the middle of an emoji
  as `"Ann\ud83d"`. Then:
  - `parse_roster(br#"{"members":[{"name":"A\ud83d"}]}"#)` returns `Err(RosterShape)`. Go returns
    the member with the name `"A�"` (both confirmed by running them).
  - `reduce(200, br#"{"ok":true,"member":"Ann\ud83d"}"#)` gives `Unreachable`. The envelope cannot
    be parsed, so every sync whose roster holds that name counts as an outage until the hub's data
    changes.
  - A `link/status` answer with that member name is never OK, so `link::wait` polls until the code
    expires: that member can never link.
  - Go syncs and links in both cases. `wire.go` says outright that one odd display name on the hub
    must not turn every sync into an outage.
- **Confidence:** certain on the behaviour. How often the hub emits a lone surrogate is likely
  but unverified.
- **Fix:** before `serde_json`, replace any `\uD800`–`\uDFFF` escape that is not part of a valid
  pair with `�` (a small pass over the bytes, inside strings only). Add rows such as
  `{"members":[{"name":"A\ud83d"}]}` and `x\udc00y` to `wireRoster`, and a status/sync body to
  `hubAnswers`, so that Go pins the result.

### 2. The new zone-split golden row does not tell the first `%25` from the last

- **file:line** `companion/internal/golden/golden_test.go:341` (`"https://[::1%25a%25b]"`, added
  in `b64c598` "for the first-versus-last %25 zone split"). The rule it means to pin is in
  `companion-app/core/src/hub/origin.rs:182`.
- **Failure:** with `rfind` the host part `[::1%25a` decodes to `[::1%a` and the zone `%25b` to
  `%b`. That gives `https://[::1%a%b]`, the same bytes Go and `find` give. Going back to `rfind`
  passes every row. Two rows that do tell them apart, both checked against Go 1.24.13:
  - `https://[::1%25%41%25x]`: Go gives `https://[::1%A%x]`. `rfind` refuses it, because `%41`
    falls in host mode.
  - `https://[::1%25x%C3%A9%25y]`: Go refuses it. `rfind` accepts it, since `%C3%A9` falls in host
    mode and the IPv6 check only looks at the part before `%`. That is looser than Go, against the
    module's "never looser" claim.
- **Confidence:** certain. Each input was run against the Go toolchain and against the Rust core.
- **Fix:** add the two inputs above to `hubOrigin`.

### 3. `UreqTransport::new` chooses a proxy differently from Go's default client, though its doc says it does the same

- **file:line** `companion-app/core/src/transport/ureq.rs:26-29`. ureq's `Proxy::try_from_env`
  takes the first of `ALL_PROXY`, `HTTPS_PROXY` and `HTTP_PROXY` for every scheme. It exempts only
  hosts that `NO_PROXY` names, never loopback. Go's `ProxyFromEnvironment` ignores `ALL_PROXY`,
  uses `HTTP_PROXY` only for `http`, and never proxies `localhost` or loopback IPs.
- **Failure:** with `HTTPS_PROXY=http://127.0.0.1:9` set and the hub at `http://127.0.0.1:<port>`
  (the one http origin `parse_origin` allows), `UreqTransport::new(..).post` returned
  `Err(Failed("io: Connection refused"))`. The same call without the variable got the answer.
  Go connects directly in both cases. Two more cases:
  - A machine with only `http_proxy` set sends `https://` hub traffic through it as a CONNECT
    tunnel. Go sends it direct.
  - The loopback tests use `direct()`, so none of them covers this.
- **Confidence:** certain. Checked in ureq 3.6.0's source and by running it.
- **Fix:** pick the proxy per scheme, or at least skip it for loopback hosts. Otherwise correct
  the doc comment and record the difference with the other Go/contract disagreements.

### 4. Link-flow branches in this diff that no test covers

- **file:line** `companion-app/core/src/link.rs:123-126` and `:162`, and
  `companion-app/core/src/hub.rs:216-219`.
- **Failure:** each of these regressions would pass every test:
  - `start` on 400/413 mapped to anything other than `LinkError::Rejected`. Go's
    `TestStartRefusals` covers this case; only 429 is tested here.
  - `start` on 500 or a redirect no longer giving `Unreachable("status 500")`.
  - `wait` on 400/413 retrying instead of stopping.
  - `Client::post` sending the request after `seq.reserve()` failed. That breaks "on disk before
    it is used".
- **Confidence:** certain. I searched the tests for these branches.
- **Fix:** in `tests/link.rs`, override answers of 400 and 500 for `start` and 413 for
  `link/status`. Use a `SeqStore` whose `reserve` fails and assert that the transport was never
  called.

### 5. The log assertion in `e2e.rs` proves nothing about the library

- **file:line** `companion-app/core/tests/e2e.rs:31` and `:59-61`. The test writes the line it
  then checks (`p.code.len()`), and nothing in the crate calls `Logger::log`. The assertions that
  the log holds neither the code nor the public key therefore always pass. The module doc
  promises "what the log may hold".
- **Failure:** a later change that logs `{answer:?}` would put the link code in the log.
  `Answer.body` of `start_link` and `Pending`'s derived `Debug` both contain the code, and this
  test would stay green.
- **Confidence:** certain.
- **Fix:** drop the claim. Or, once a caller logs, assert on what that caller writes.

**What carried it:** running Go 1.24.13 and the Rust core side by side on candidate inputs, from a
scratch copy of `HEAD` with a probe crate. It turned three suspicions (the drift, the zone split,
surrogates) into confirmed results and dropped others.
