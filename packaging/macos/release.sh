#!/usr/bin/env bash
# Local release for Apple Silicon: build, sign (Developer ID), DMG, notarize, staple, verify, checksum.
# Run by the maintainer on a Mac with the Developer ID certificate. Never in CI.
#   WM_SIGN_IDENTITY (or CM_SIGN_IDENTITY)   "Developer ID Application: NAME (TEAMID)" (or its SHA-1) in an unlocked keychain
#   notary credentials as in notarize.sh (APPLE_API_KEY_* | APPLE_ID/TEAM_ID/APP_PASSWORD | WM_NOTARY_PROFILE)
# Publishing (gh release create) stays a manual step after you have tried the DMG.
set -euo pipefail
# CraftMann names (as used for capturemann) work too; WM_* wins when both are set.
WM_SIGN_IDENTITY="${WM_SIGN_IDENTITY:-${CM_SIGN_IDENTITY:-}}"
WM_KEYCHAIN="${WM_KEYCHAIN:-${CM_KEYCHAIN:-}}"
cd "$(dirname "$0")/../.."
case "${WM_SIGN_IDENTITY:-}" in ""|"-") echo "release.sh: set WM_SIGN_IDENTITY to your Developer ID Application identity" >&2; exit 1 ;; esac
bash packaging/macos/notarize.sh --check-env >/dev/null || { bash packaging/macos/notarize.sh --check-env; exit 1; }
VERSION="$(awk '/^\[workspace\.package\]/{f=1;next} /^\[/{f=0} f && /^version *=/{gsub(/^[^"]*"|".*$/,""); print; exit}' Cargo.toml)"
DMG="target/bundle/WiseMann-$VERSION-arm64.dmg"
bash packaging/macos/bundle.sh
bash packaging/macos/dmg.sh target/bundle/WiseMann.app "$DMG"
bash packaging/macos/notarize.sh "$DMG"
bash packaging/macos/verify-release.sh "$DMG"
echo "release ready: $DMG (and $DMG.sha256)"
