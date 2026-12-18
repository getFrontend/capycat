#!/bin/sh
# Builds CapyCat.app around a (universal) binary and signs it ad hoc.
# Usage: sh macos/bundle.sh <binary> <version> <output-dir>
set -eu
BIN=$1
VERSION=$2
OUT=$3

APP="$OUT/CapyCat.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/CapyCat"
chmod +x "$APP/Contents/MacOS/CapyCat"
sed "s/@VERSION@/$VERSION/g" macos/Info.plist > "$APP/Contents/Info.plist"
printf 'APPL????' > "$APP/Contents/PkgInfo"

ICONSET="$(mktemp -d)/CapyCat.iconset"
cargo run --quiet --release --example gen_icon -- iconset "$ICONSET"
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/CapyCat.icns"

# Ad-hoc signature: no Apple Developer ID, so Gatekeeper still asks once.
codesign --force --sign - --timestamp=none "$APP"
codesign --verify --verbose=2 "$APP"
