#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

version=$(grep -m1 '^version' Cargo.toml | cut -d'"' -f2)

rustup target add aarch64-apple-darwin x86_64-apple-darwin >/dev/null
cargo build --release --target aarch64-apple-darwin
cargo build --release --target x86_64-apple-darwin

iconset=$(mktemp -d)/MPets.iconset
mkdir -p "$iconset"
sips -s format png assets/icon.ico --out "$iconset/base.png" >/dev/null
for s in 16 32 128 256 512; do
    sips -z $s $s "$iconset/base.png" --out "$iconset/icon_${s}x${s}.png" >/dev/null
    sips -z $((s * 2)) $((s * 2)) "$iconset/base.png" --out "$iconset/icon_${s}x${s}@2x.png" >/dev/null
done
rm "$iconset/base.png"
icns=$(mktemp -d)/MPets.icns
iconutil -c icns "$iconset" -o "$icns"

notarize=
if [ -n "${MPETS_SIGN_ID:-}" ] && [ -n "${APPLE_ID:-}" ] && [ -n "${APPLE_TEAM_ID:-}" ] && [ -n "${APPLE_APP_PASSWORD:-}" ]; then
    notarize=1
fi

# One app per chip: a universal app holds both programs and is too big for the download site.
for pair in aarch64:arm64 x86_64:x64; do
    triple=${pair%%:*}-apple-darwin
    arch=${pair##*:}
    dir=dist/$arch
    app=$dir/MPets.app
    zip="MPets-v$version-macos-$arch.zip"

    rm -rf "$dir"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    cp "target/$triple/release/mpets" "$app/Contents/MacOS/mpets"
    sed "s/__VERSION__/$version/g" macos/Info.plist > "$app/Contents/Info.plist"
    cp "$icns" "$app/Contents/Resources/MPets.icns"

    # Apple Silicon only runs signed code: without a Developer ID the app gets an ad-hoc signature.
    if [ -n "${MPETS_SIGN_ID:-}" ]; then
        codesign --force --timestamp --options runtime --entitlements macos/entitlements.plist --sign "$MPETS_SIGN_ID" "$app"
    else
        codesign --force --sign - --entitlements macos/entitlements.plist "$app"
    fi
    rm -f "dist/$zip"
    ditto -c -k --keepParent "$app" "dist/$zip"

    # With an Apple ID app password, Apple checks the signed app and the ticket is stapled to it,
    # so it opens with a double click.
    if [ -n "$notarize" ]; then
        xcrun notarytool submit "dist/$zip" --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_PASSWORD" --wait
        xcrun stapler staple "$app"
        rm "dist/$zip"
        ditto -c -k --keepParent "$app" "dist/$zip"
    fi
    echo "Built dist/$zip"
done
