#!/bin/sh
set -eu

cd "$(dirname "$0")/.."
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.2}"
cargo build --locked --release --bin qaptar "$@"
target_dir=${CARGO_TARGET_DIR:-target}
bundle="$target_dir/bundle/Qaptar.app"
contents="$bundle/Contents"
mkdir -p "$contents/MacOS" "$contents/Resources"

cp "$target_dir/release/qaptar" "$contents/MacOS/qaptar"
cp src-rune/macos/Info.plist "$contents/Info.plist"
cp src-rune/macos/icon.icns "$contents/Resources/icon.icns"
codesign --force --sign "${QAPTAR_CODESIGN_IDENTITY:--}" "$bundle"
codesign --verify --strict "$bundle"
printf '%s\n' "$bundle"
