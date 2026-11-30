#!/usr/bin/env bash
# Local release: build, sign (Developer ID), notarize, staple, DMG, checksum, publish.
# Run by the maintainer on a Mac with the CraftMann Developer ID certificate. Never in CI.
# Implemented in M7; this stub only documents the contract so nothing signs by accident.
set -euo pipefail
echo "release.sh is implemented in milestone M7 (spec 02, Signing and release)." >&2
echo "Steps: bundle.sh -> codesign --options runtime + entitlements.plist -> notarytool submit --wait -> stapler staple -> hdiutil DMG -> shasum -a 256 -> gh release create vX.Y.Z" >&2
exit 1
