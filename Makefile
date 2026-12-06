.PHONY: lint test check golint gotest golden rslint rstest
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
# Rewrites the golden vectors the Rust core is tested against from the Go implementation.
golden:
	GOLDEN_WRITE=1 go test -count=1 ./companion/internal/golden
check: lint test golint gotest
rslint:
	cd companion-app && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
rstest:
	cd companion-app && cargo test --workspace --locked
