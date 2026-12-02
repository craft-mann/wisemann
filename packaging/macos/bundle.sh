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
PROFILE="${WM_PROFILE:-release}"
FLAGS=(); [ "$PROFILE" = release ] || FLAGS=(--debug)
(cd apps/desktop && cargo tauri build ${FLAGS[@]+"${FLAGS[@]}"} --bundles app)
cargo build $([ "$PROFILE" = release ] && echo --release) -p wm-cli -p wm-mcp -p wm-daemon
SRC="target/$([ "$PROFILE" = release ] && echo release || echo debug)"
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
