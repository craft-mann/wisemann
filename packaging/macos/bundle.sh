#!/usr/bin/env bash
# Assemble target/bundle/WiseMann.app: the Tauri app plus the `wisemann` CLI, `wm-mcp` and `wm-daemon`
# in Contents/MacOS, signed ad-hoc (or with $WM_SIGN_IDENTITY) with the Hardened Runtime and no entitlements (the app is not
# sandboxed). The CLI and MCP helpers are clients started from a terminal or an agent.
set -euo pipefail
# CraftMann names (as used for capturemann) work too; WM_* wins when both are set.
WM_SIGN_IDENTITY="${WM_SIGN_IDENTITY:-${CM_SIGN_IDENTITY:-}}"
WM_KEYCHAIN="${WM_KEYCHAIN:-${CM_KEYCHAIN:-}}"
cd "$(dirname "$0")/../.."
ID="${WM_SIGN_IDENTITY:--}"
# A real identity needs the hardened runtime (always on here) and a secure timestamp for notarization.
TS=(); [ "$ID" = "-" ] || TS=(--timestamp)
[ -z "${WM_KEYCHAIN:-}" ] || TS+=(--keychain "$WM_KEYCHAIN")
# WM_PROFILE=release (default): the shipping build. WM_PROFILE=dev: the same app built fast for trying changes
# (release optimisation, but 16 codegen units, incremental, no strip, its own target dir so it never rebuilds the
# shipping artefacts). Never ship a dev bundle: `make release` always uses release.
PROFILE="${WM_PROFILE:-release}"
if [ "$PROFILE" = dev ]; then
  export CARGO_TARGET_DIR="$PWD/target/dev-bundle"
  export CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_INCREMENTAL=true \
    CARGO_PROFILE_RELEASE_STRIP=none CARGO_PROFILE_RELEASE_LTO=off
  TARGET="$CARGO_TARGET_DIR"
else
  TARGET="target"
fi
# `cargo tauri build` sets this from tauri.conf.json (minimumSystemVersion) for its own cargo run. If the second cargo
# run below does not have it too, every C-building crate (zstd, ring, sqlite, lz4) sees a changed environment and
# rebuilds, and so does everything on top of them (arrow, lance): each bundle then costs a cold build.
export MACOSX_DEPLOYMENT_TARGET=14.0
(cd apps/desktop && cargo tauri build --bundles app)
cargo build --release -p wm-cli -p wm-mcp -p wm-daemon
SRC="$TARGET/release"
APP="$SRC/bundle/macos/WiseMann.app"
# The licences travel inside the app (Apache-2.0 for WiseMann, NOTICE, and the notices of every shipped crate).
mkdir -p "$APP/Contents/Resources"
for f in LICENSE NOTICE THIRD_PARTY_LICENSES.md; do cp "$f" "$APP/Contents/Resources/$f"; done
for b in wisemann wm-mcp wm-daemon; do
  cp "$SRC/$b" "$APP/Contents/MacOS/$b"
  codesign --force --options runtime ${TS[@]+"${TS[@]}"} --sign "$ID" "$APP/Contents/MacOS/$b"
done
codesign --force --options runtime ${TS[@]+"${TS[@]}"} --sign "$ID" --entitlements packaging/macos/entitlements.plist "$APP"
codesign --verify --strict --verbose=2 "$APP"
mkdir -p target/bundle && rm -rf target/bundle/WiseMann.app && cp -R "$APP" target/bundle/WiseMann.app
du -sh target/bundle/WiseMann.app
echo "target/bundle/WiseMann.app"
# Build copies share the bundle id of the installed app. Spotlight registers them with LaunchServices and macOS
# may then hide the installed WiseMann from Launchpad (Apps), so take them out of LaunchServices again.
LSREG=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
if [ -x "$LSREG" ]; then
  for a in "$PWD"/target/bundle/WiseMann.app "$PWD"/target/release/bundle/macos/WiseMann.app \
           "$PWD"/target/dev-bundle/release/bundle/macos/WiseMann.app; do
    [ -d "$a" ] && "$LSREG" -u "$a" || true
  done
fi
