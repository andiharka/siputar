#!/bin/bash
# Run from the root of a SIPUTAR 0.9.0-rc.1 checkout with the Mac test patch.
set -eu -o pipefail
[ "$(uname -m)" = arm64 ] || { echo "Requires an Apple Silicon build host."; exit 1; }
out="$PWD/dist-mac-lifecycle"
app="$out/SIPUTAR Native.app"
zip="$out/SIPUTAR-Native-0.9.0-rc.1-macOS-arm64-lifecycle.zip"
[ ! -e "$app" ] && [ ! -e "$zip" ] || { echo 'Choose a fresh output folder.'; exit 1; }
cargo +1.100.1 build -j 4 --release --locked --manifest-path apps/gpui/Cargo.toml
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 apps/gpui/target/release/siputar-desktop "$app/Contents/MacOS/SIPUTAR"
cp src-tauri/icons/icon.icns "$app/Contents/Resources/SIPUTAR.icns"
cp apps/gpui/LICENSE-GPUI LICENSE "$app/Contents/Resources/"
cp apps/gpui/README-macOS.md "$app/Contents/Resources/"
cat > "$app/Contents/Info.plist" <<'PLIST'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleDevelopmentRegion</key><string>en</string>
  <key>CFBundleLocalizations</key><array><string>en</string><string>id</string></array>
  <key>CFBundleDisplayName</key><string>SIPUTAR Native</string>
  <key>CFBundleName</key><string>SIPUTAR Native</string>
  <key>CFBundleIdentifier</key><string>com.disperpusip.siputar.gpui.mac-test</string>
  <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
  <key>CFBundleExecutable</key><string>SIPUTAR</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>SIPUTAR.icns</string>
  <key>CFBundleShortVersionString</key><string>0.9.0</string>
  <key>CFBundleVersion</key><string>9004</string>
  <key>NSHumanReadableCopyright</key><string>SIPUTAR Native 0.9.0-rc.1 · Apple Silicon test build 4 · GPL-3.0</string>
  <key>LSMinimumSystemVersion</key><string>13.0</string>
  <key>NSHighResolutionCapable</key><true/>
  <key>NSPrincipalClass</key><string>NSApplication</string>
  <key>LSApplicationCategoryType</key><string>public.app-category.music</string>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
codesign --force --sign - --timestamp=none "$app"
codesign --verify --deep --strict --verbose=2 "$app"
ditto -c -k --norsrc --keepParent "$app" "$zip"
shasum -a 256 "$zip"
echo "App bundle: $app"
