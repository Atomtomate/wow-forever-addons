.PHONY: lint test check golint gotest golden golden-coreb rslint rstest
lint:
	luacheck addons spec --no-cache
test:
	busted
golint:
	test -z "$$(gofmt -l .)"
	go vet ./...
	GOOS=windows GOARCH=amd64 go vet ./...
gotest:
	go test ./...
# Rewrites every golden vector the Rust core is tested against from the Go implementation: the
# wire, hub, config, log and link vectors here (companion/internal/golden), and golden-coreb below.
golden: golden-coreb
	GOLDEN_WRITE=1 go test -count=1 ./companion/internal/golden
check: lint test golint gotest
rslint:
	cd companion-app && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
rstest:
	cd companion-app && cargo test --workspace --locked
# Regenerates the Rust core's golden vectors from the Go packages (the folder's own attributes
# file stays); commit the result. `go test` fails while the committed files differ.
GOLDEN_COREB = companion-app/core/tests/golden-coreb
golden-coreb:
	find $(GOLDEN_COREB) -mindepth 1 -not -name '.git*' -delete
	go run ./companion/cmd/golden-coreb -out $(GOLDEN_COREB)
