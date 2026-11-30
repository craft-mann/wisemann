.PHONY: check test fmt lint deny ui dev bundle release parity

check: fmt lint test

fmt:
	cargo fmt --all -- --check

lint:
	cargo clippy --workspace --all-targets --locked -- -D warnings

test:
	cargo nextest run --workspace --locked

parity:
	cargo test --locked -p wm-cli --test parity -p wm-mcp --test parity_and_e2e

deny:
	cargo deny check

# Desktop app (M0): trunk builds apps/ui into dist/, Tauri wraps it.
ui:
	cd apps/ui && trunk build

dev:
	cd apps/desktop && cargo tauri dev

bundle:
	packaging/macos/bundle.sh

# Run by the maintainer on a Mac with the Developer ID certificate. Never in CI.
release:
	packaging/macos/release.sh
