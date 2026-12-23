.PHONY: lint test check rslint rstest
lint:
	luacheck addons spec --no-cache
test:
	busted
check: lint test
rslint:
	cd companion-app && cargo fmt --all --check && cargo clippy --workspace --all-targets --locked -- -D warnings
rstest:
	cd companion-app && cargo test --workspace --locked
