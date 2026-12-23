#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)
app=dist/MPets.app

rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
lipo -create -output "$app/Contents/MacOS/mpets" \
    target/aarch64-apple-darwin/release/mpets target/x86_64-apple-darwin/release/mpets
sed "s/__VERSION__/$version/g" macos/Info.plist > "$app/Contents/Info.plist"

iconset=$(mktemp -d)/MPets.iconset
mkdir -p "$iconset"
sips -s format png assets/icon.ico --out "$iconset/base.png" >/dev/null
for s in 16 32 128 256 512; do
    sips -z $s $s "$iconset/base.png" --out "$iconset/icon_${s}x${s}.png" >/dev/null
    sips -z $((s * 2)) $((s * 2)) "$iconset/base.png" --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
rm "$iconset/base.png"
iconutil -c icns "$iconset" -o "$app/Contents/Resources/MPets.icns"

zip="MPets-v$version-macos.zip"
pack() { (cd dist && rm -f "$zip" && ditto -c -k --keepParent MPets.app "$zip"); }

# Apple Silicon only runs signed code: without a Developer ID the app gets an ad-hoc signature.
if [ -n "${MPETS_SIGN_ID:-}" ]; then
    codesign --force --timestamp --options runtime --entitlements macos/entitlements.plist --sign "$MPETS_SIGN_ID" "$app"
else
    codesign --force --sign - --entitlements macos/entitlements.plist "$app"
fi
pack

# With an Apple ID app password, Apple checks the signed app and the ticket is stapled to it,
# so it opens with a double click.
if [ -n "${MPETS_SIGN_ID:-}" ] && [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ]; then
    xcrun notarytool submit "dist/$zip" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" --wait
    xcrun stapler staple "$app"
    pack
fi
echo "Built dist/$zip"
