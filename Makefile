.PHONY: check test fmt lint deny ui dev bundle bundle-dev release parity dmg notarize verify-release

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

# Fast local bundle for trying changes (own target dir, fewer optimisations). Not for shipping: use `make release`.
bundle-dev:
	WM_PROFILE=dev packaging/macos/bundle.sh

# Release (Apple Silicon only; there is no x86_64 build). Run by the maintainer on a Mac with the Developer ID
# certificate: WM_SIGN_IDENTITY plus notary credentials (see packaging/macos/notarize.sh). Never in CI.
VERSION := $(shell awk '/^\[workspace\.package\]/{f=1;next} /^\[/{f=0} f && /^version *=/{gsub(/^[^"]*"|".*$$/,""); print; exit}' Cargo.toml)
DMG ?= target/bundle/WiseMann-$(VERSION)-arm64.dmg

dmg:
	packaging/macos/dmg.sh target/bundle/WiseMann.app "$(DMG)"

notarize:
	packaging/macos/notarize.sh "$(DMG)"

verify-release:
	packaging/macos/verify-release.sh $(ARGS) "$(DMG)"

# bundle (signed, hardened) -> dmg -> notarize + staple -> verify. ARGS=--allow-unsigned for local trials.
release:
	packaging/macos/release.sh
