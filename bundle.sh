#!/bin/bash
# Builds dist/Glint.app. Pass --quick for a faster, slightly larger build.
set -euo pipefail
cd "$(dirname "$0")"
# Keeps this computer's folder names, and with them the user's name, out of the program.
export RUSTFLAGS="${RUSTFLAGS:-} --remap-path-prefix=$HOME=/build"
export CFLAGS="${CFLAGS:-} -ffile-prefix-map=$HOME=/build"
profile=release
[ "${1:-}" = "--quick" ] && profile=quick
export MACOSX_DEPLOYMENT_TARGET=14.0
cargo build --profile "$profile" --bin glint
app=dist/Glint.app
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "target/$profile/glint" "$app/Contents/MacOS/glint"
cp assets/Glint.icns "$app/Contents/Resources/Glint.icns"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>Glint</string>
  <key>CFBundleIdentifier</key><string>app.glint.launcher</string>
  <key>CFBundleExecutable</key><string>glint</string>
  <key>CFBundleIconFile</key><string>Glint</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleShortVersionString</key><string>$version</string>
  <key>CFBundleVersion</key><string>$version</string>
  <key>LSMinimumSystemVersion</key><string>14.0</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.games</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSMicrophoneUsageDescription</key><string>Minecraft mods for voice chat use the microphone.</string>
</dict></plist>
PLIST
codesign --force --sign - "$app"
echo "Built $app ($(du -sh "$app" | cut -f1 | tr -d ' '))"
