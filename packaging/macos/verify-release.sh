#!/usr/bin/env bash
# Checks a release DMG: signature, hardened runtime, entitlements, notarization ticket, Gatekeeper,
# Apple Silicon only, version. Usage: verify-release.sh [--allow-unsigned] <WiseMann-x.y.z-arm64.dmg>
set -euo pipefail
die() { echo "verify-release.sh: FAIL: $*" >&2; exit 1; }
allow_unsigned=0; dmg=""
for a in "$@"; do case "$a" in --allow-unsigned) allow_unsigned=1 ;; *) dmg="$a" ;; esac; done
[ -f "$dmg" ] || die "usage: verify-release.sh [--allow-unsigned] <file.dmg>"
want="$(awk '/^\[workspace\.package\]/{f=1;next} /^\[/{f=0} f && /^version *=/{gsub(/^[^"]*"|".*$/,""); print; exit}' "$(dirname "$0")/../../Cargo.toml")"
mnt="$(mktemp -d "${TMPDIR:-/tmp}/wmverify.XXXXXX")"
cleanup() { hdiutil detach -quiet "$mnt" 2>/dev/null || true; rmdir "$mnt" 2>/dev/null || true; }
trap cleanup EXIT
hdiutil attach -quiet -nobrowse -readonly -mountpoint "$mnt" "$dmg" >/dev/null || die "cannot mount the DMG"
app="$mnt/WiseMann.app"; [ -d "$app" ] || die "WiseMann.app is not in the DMG"
[ -L "$mnt/Applications" ] || die "no /Applications link in the DMG"
ver="$(/usr/libexec/PlistBuddy -c 'Print :CFBundleShortVersionString' "$app/Contents/Info.plist")"
[ "$ver" = "$want" ] || die "app version $ver != workspace version $want"
for b in wm-desktop wisemann wm-mcp wm-daemon; do
  f="$app/Contents/MacOS/$b"; [ -x "$f" ] || die "missing $b"
  lipo -archs "$f" | grep -qx arm64 || die "$b is not arm64-only: $(lipo -archs "$f")"
done
codesign --verify --deep --strict "$app" || die "code signature does not verify"
if [ "$allow_unsigned" = 0 ]; then
  info="$(codesign -dvv "$app" 2>&1)"
  echo "$info" | grep -q "flags=.*runtime" || die "hardened runtime is off"
  echo "$info" | grep -q "Authority=Developer ID Application" || die "not signed with a Developer ID Application identity"
  echo "$info" | grep -q "^Timestamp=" || die "no secure timestamp"
  ents="$(codesign -d --entitlements - "$app" 2>/dev/null || true)"
  # Not sandboxed (owner decision): and never a debuggable build.
  echo "$ents" | grep -q "com.apple.security.get-task-allow" && die "get-task-allow is set: this is a debug signature"
  echo "$ents" | grep -q "com.apple.security.app-sandbox" && die "the app is sandboxed; the release is meant to be a regular Developer ID app"
  xcrun stapler validate "$dmg" >/dev/null || die "no notarization ticket stapled to the DMG"
  spctl --assess --type open --context context:primary-signature "$dmg" || die "Gatekeeper rejects the DMG"
  spctl --assess --type execute "$app" || die "Gatekeeper rejects the app"
fi
echo "verify-release OK: $(basename "$dmg") (version $ver)"
