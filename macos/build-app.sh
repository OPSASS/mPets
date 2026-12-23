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

# Apple Silicon only runs signed code: without a Developer ID the app gets an ad-hoc signature.
codesign --force --deep --sign "${MPETS_SIGN_ID:--}" "$app"

(cd dist && rm -f "MPets-v$version-macos.zip" && ditto -c -k --keepParent MPets.app "MPets-v$version-macos.zip")
echo "Built dist/MPets-v$version-macos.zip"
