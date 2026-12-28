#!/usr/bin/env bash
# The Finder, Spotlight and the Dock start a bundle and nothing else:
# the bare binary can only be started from another terminal.
set -euo pipefail

name=Flux
binary=flux
package=flux-engine
plist=macos/Info.plist
# 1024 by 1024. Every size an icon holds is cut from it.
icon=macos/icon.png
icon_sizes=(16 32 128 256 512)

install_dir="${FLUX_INSTALL_DIR:-/Applications}"
# `-` signs with no certificate. macOS then takes every build for a
# new app and asks again for each folder it was let into; a
# certificate named here keeps what was granted.
identity="${FLUX_SIGN_IDENTITY:--}"

cd "$(git rev-parse --show-toplevel)"

install=no
case "${1:-}" in
    "") ;;
    --install) install=yes ;;
    *)
        echo "bundle: \`$1\` is not a way to make the app (--install, or nothing to make it and leave it in target/)" >&2
        exit 2
        ;;
esac

if [ "$(uname -s)" != Darwin ]; then
    echo "bundle: an app bundle is made on a Mac, and this is $(uname -s)" >&2
    exit 1
fi

step() {
    echo "==> $*"
    "$@"
}

step cargo build --release --locked --package "$package"

# Cargo writes `…#0.7.0`, or `…#name@0.7.0` for a package whose folder
# has another name.
version=$(cargo pkgid --package "$package")
version=${version##*[#@]}

release="${CARGO_TARGET_DIR:-target}/release"
app="$release/$name.app"
contents="$app/Contents"

# A file left from the last build is not in the new signature, and
# macOS refuses a bundle that holds one.
rm -rf "$app"
mkdir -p "$contents/MacOS" "$contents/Resources"
cp "$release/$binary" "$contents/MacOS/$binary"
cp "$plist" "$contents/Info.plist"
plutil -replace CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -replace CFBundleVersion -string "$version" "$contents/Info.plist"

if [ -f "$icon" ]; then
    scratch=$(mktemp -d)
    trap 'rm -rf "$scratch"' EXIT
    iconset="$scratch/$name.iconset"
    mkdir "$iconset"
    for size in "${icon_sizes[@]}"; do
        twice=$((size * 2))
        sips --resampleHeightWidth "$size" "$size" "$icon" \
            --out "$iconset/icon_${size}x${size}.png" >/dev/null
        sips --resampleHeightWidth "$twice" "$twice" "$icon" \
            --out "$iconset/icon_${size}x${size}@2x.png" >/dev/null
    done
    step iconutil --convert icns --output "$contents/Resources/$name.icns" "$iconset"
    plutil -insert CFBundleIconFile -string "$name" "$contents/Info.plist"
else
    echo "bundle: no $icon: $name.app has the plain icon macOS gives an app with none" >&2
fi

step codesign --force --sign "$identity" "$app"
step codesign --verify --strict "$app"
echo "==> made $app ($version)"

if [ "$install" = yes ]; then
    installed="$install_dir/$name.app"
    echo "==> replacing $installed"
    rm -rf "$installed"
    step ditto "$app" "$installed"
fi
