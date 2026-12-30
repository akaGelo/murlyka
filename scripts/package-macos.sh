#!/bin/sh
# Stages the macOS release archive as a zipped Murlyka.app bundle with
# bundled sherpa-onnx dylibs.
# Usage: scripts/package-macos.sh [SHERPA_ONNX_LIB_DIR]
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
LIB_DIR="${1:-${SHERPA_ONNX_LIB_DIR:-}}"
BIN="$ROOT/target/release/murlyka"
ICON_SRC="$ROOT/crates/murlyka/assets/app-icon-1024.png"
DIST="$ROOT/dist"
APP_NAME="Murlyka.app"
BUNDLE_ID="com.github.akagelo.murlyka"
DESIGNATED_REQUIREMENT="=designated => identifier \"$BUNDLE_ID\""
STAGE="$DIST/$APP_NAME"
CONTENTS="$STAGE/Contents"
MACOS_DIR="$CONTENTS/MacOS"
RESOURCES_DIR="$CONTENTS/Resources"

fail() {
    printf 'package-macos: %s\n' "$1" >&2
    exit 1
}

[ -n "$LIB_DIR" ] || fail "set SHERPA_ONNX_LIB_DIR or pass the sherpa lib directory as the first argument"
[ -d "$LIB_DIR" ] || fail "sherpa lib directory not found: $LIB_DIR"
[ -f "$LIB_DIR/libsherpa-onnx-c-api.dylib" ] || fail "missing $LIB_DIR/libsherpa-onnx-c-api.dylib"
[ -f "$LIB_DIR/libonnxruntime.dylib" ] || fail "missing $LIB_DIR/libonnxruntime.dylib"
[ -f "$BIN" ] || fail "missing $BIN; build it first with: cargo build --release --locked --features sherpa"
[ -f "$ICON_SRC" ] || fail "missing $ICON_SRC"
for doc in LICENSE THIRD_PARTY.md README.md; do
    [ -f "$ROOT/$doc" ] || fail "missing $ROOT/$doc"
done
[ -d "$ROOT/LICENSES" ] || fail "missing $ROOT/LICENSES"

[ "$(uname -s)" = "Darwin" ] || fail "this script must run on macOS"
case "$(uname -m)" in
    arm64) TARGET="aarch64-apple-darwin" ;;
    x86_64) TARGET="x86_64-apple-darwin" ;;
    *) fail "unsupported architecture: $(uname -m) (macOS arm64 or x86_64 is required)" ;;
esac
ZIP="$DIST/murlyka-$TARGET.zip"

VERSION=$(awk '
    /^\[workspace\.package\]/ { in_section = 1; next }
    /^\[/ { in_section = 0 }
    in_section && $1 == "version" {
        gsub(/"/, "", $3)
        print $3
        exit
    }
' "$ROOT/Cargo.toml")
[ -n "$VERSION" ] || fail "cannot determine workspace version from $ROOT/Cargo.toml"

for tool in codesign otool install_name_tool plutil ditto sips iconutil; do
    command -v "$tool" >/dev/null 2>&1 || fail "required macOS tool not found: $tool"
done

TMP_DIR=""
cleanup() {
    [ -z "$TMP_DIR" ] || rm -rf "$TMP_DIR"
}
trap cleanup EXIT HUP INT TERM
TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/murlyka-package.XXXXXX") || fail "cannot create temporary directory"
RPATH_LIST="$TMP_DIR/rpaths"
UNPACK_DIR="$TMP_DIR/unpack"

rm -rf "$STAGE"
mkdir -p "$MACOS_DIR" "$RESOURCES_DIR"
install -m 0755 "$BIN" "$MACOS_DIR/murlyka"
install -m 0755 "$LIB_DIR/libsherpa-onnx-c-api.dylib" "$MACOS_DIR/libsherpa-onnx-c-api.dylib"
install -m 0755 "$LIB_DIR/libonnxruntime.dylib" "$MACOS_DIR/libonnxruntime.dylib"
install -m 0644 "$ROOT/LICENSE" "$RESOURCES_DIR/LICENSE"
install -m 0644 "$ROOT/THIRD_PARTY.md" "$RESOURCES_DIR/THIRD_PARTY.md"
install -m 0644 "$ROOT/README.md" "$RESOURCES_DIR/README.md"
cp -R "$ROOT/LICENSES" "$RESOURCES_DIR/LICENSES"

cat > "$CONTENTS/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleDevelopmentRegion</key>
  <string>ru</string>
  <key>CFBundleDisplayName</key>
  <string>Мурлыка</string>
  <key>CFBundleExecutable</key>
  <string>murlyka</string>
  <key>CFBundleIconFile</key>
  <string>AppIcon</string>
  <key>CFBundleIdentifier</key>
  <string>${BUNDLE_ID}</string>
  <key>CFBundleInfoDictionaryVersion</key>
  <string>6.0</string>
  <key>CFBundleName</key>
  <string>Murlyka</string>
  <key>CFBundlePackageType</key>
  <string>APPL</string>
  <key>CFBundleShortVersionString</key>
  <string>${VERSION}</string>
  <key>CFBundleVersion</key>
  <string>${VERSION}</string>
  <key>LSMinimumSystemVersion</key>
  <string>12.0</string>
  <key>LSUIElement</key>
  <true/>
  <key>NSHighResolutionCapable</key>
  <true/>
  <key>NSMicrophoneUsageDescription</key>
  <string>Мурлыка записывает голос с микрофона, чтобы распознать диктовку локально на этом компьютере.</string>
</dict>
</plist>
EOF
plutil -lint "$CONTENTS/Info.plist" >/dev/null
check_plist_value() {
    actual=$(plutil -extract "$1" raw "$CONTENTS/Info.plist") || fail "cannot read $1 from Info.plist"
    [ "$actual" = "$2" ] || fail "Info.plist $1 is '$actual', expected '$2'"
}
check_plist_value CFBundleIdentifier "$BUNDLE_ID"
check_plist_value CFBundleExecutable murlyka
check_plist_value CFBundleShortVersionString "$VERSION"
check_plist_value CFBundleVersion "$VERSION"
check_plist_value LSUIElement true
check_plist_value CFBundleIconFile AppIcon
microphone_description=$(plutil -extract NSMicrophoneUsageDescription raw "$CONTENTS/Info.plist") || fail "cannot read NSMicrophoneUsageDescription from Info.plist"
[ -n "$microphone_description" ] || fail "NSMicrophoneUsageDescription is empty"

ICONSET="$TMP_DIR/AppIcon.iconset"
mkdir -p "$ICONSET"
while read -r icon_name icon_size; do
    sips -z "$icon_size" "$icon_size" "$ICON_SRC" --out "$ICONSET/$icon_name" >/dev/null \
        || fail "cannot render $icon_name from $ICON_SRC"
done <<EOF
icon_16x16.png 16
icon_16x16@2x.png 32
icon_32x32.png 32
icon_32x32@2x.png 64
icon_128x128.png 128
icon_128x128@2x.png 256
icon_256x256.png 256
icon_256x256@2x.png 512
icon_512x512.png 512
icon_512x512@2x.png 1024
EOF
iconutil -c icns "$ICONSET" -o "$RESOURCES_DIR/AppIcon.icns" \
    || fail "cannot build $RESOURCES_DIR/AppIcon.icns"

normalize_rpaths() {
    file="$1"
    otool -l "$file" | awk '/cmd LC_RPATH/ { in_rpath = 1; next } in_rpath && /path / { print $2; in_rpath = 0 }' > "$RPATH_LIST"
    loader_count=0
    while IFS= read -r rpath; do
        [ -n "$rpath" ] || continue
        if [ "$rpath" = "@loader_path" ]; then
            loader_count=$((loader_count + 1))
        else
            install_name_tool -delete_rpath "$rpath" "$file" || fail "cannot remove LC_RPATH $rpath from $file"
        fi
    done < "$RPATH_LIST"
    [ "$loader_count" -eq 1 ] || fail "$file must carry exactly one @loader_path LC_RPATH (found $loader_count)"
}

normalize_rpaths "$MACOS_DIR/murlyka"
normalize_rpaths "$MACOS_DIR/libsherpa-onnx-c-api.dylib"
normalize_rpaths "$MACOS_DIR/libonnxruntime.dylib"

codesign --force --sign - "$MACOS_DIR/libsherpa-onnx-c-api.dylib"
codesign --force --sign - "$MACOS_DIR/libonnxruntime.dylib"
codesign --force --sign - --identifier "$BUNDLE_ID" --requirements "$DESIGNATED_REQUIREMENT" "$MACOS_DIR/murlyka"
codesign --force --sign - --identifier "$BUNDLE_ID" --requirements "$DESIGNATED_REQUIREMENT" "$STAGE"

check_loader_rpath() {
    count=$(otool -l "$1" | awk '/cmd LC_RPATH/ { in_rpath = 1; next } in_rpath && /path / { print $2; in_rpath = 0 }' | grep -Fxc '@loader_path' || true)
    [ "$count" -eq 1 ] || fail "$1 must carry exactly one @loader_path LC_RPATH (found $count)"
}

check_relative_dep() {
    dep_line=$(otool -L "$1" | grep -F "$2" | head -n 1)
    case "$dep_line" in
        *"@rpath/$2"* | *"@loader_path/$2"*) ;;
        *) fail "$1 does not reference $2 via @rpath or @loader_path" ;;
    esac
}

verify_app() {
    app="$1"
    macos_dir="$app/Contents/MacOS"
    resources_dir="$app/Contents/Resources"
    [ -x "$macos_dir/murlyka" ] || fail "missing $macos_dir/murlyka"
    [ -f "$macos_dir/libsherpa-onnx-c-api.dylib" ] || fail "missing $macos_dir/libsherpa-onnx-c-api.dylib"
    [ -f "$macos_dir/libonnxruntime.dylib" ] || fail "missing $macos_dir/libonnxruntime.dylib"
    for doc in LICENSE THIRD_PARTY.md README.md LICENSES; do
        [ -e "$resources_dir/$doc" ] || fail "missing $resources_dir/$doc"
    done
    [ -f "$resources_dir/AppIcon.icns" ] || fail "missing $resources_dir/AppIcon.icns"
    icon_file=$(plutil -extract CFBundleIconFile raw "$app/Contents/Info.plist") || fail "cannot read CFBundleIconFile from $app/Contents/Info.plist"
    [ "$icon_file" = "AppIcon" ] || fail "Info.plist CFBundleIconFile is '$icon_file', expected 'AppIcon'"
    bundle_id=$(plutil -extract CFBundleIdentifier raw "$app/Contents/Info.plist") || fail "cannot read CFBundleIdentifier from $app/Contents/Info.plist"
    [ "$bundle_id" = "$BUNDLE_ID" ] || fail "Info.plist CFBundleIdentifier is '$bundle_id', expected '$BUNDLE_ID'"
    codesign --verify --deep --strict "$app" || fail "codesign verification failed for $app"
    requirement=$(codesign -d -r- "$app" 2>&1) || fail "cannot read designated requirement of $app"
    expected_requirement="designated => identifier \"$BUNDLE_ID\""
    case "$requirement" in
        *"$expected_requirement"*) ;;
        *) fail "unexpected designated requirement for $app: $requirement" ;;
    esac
    check_loader_rpath "$macos_dir/murlyka"
    check_loader_rpath "$macos_dir/libsherpa-onnx-c-api.dylib"
    check_loader_rpath "$macos_dir/libonnxruntime.dylib"
    check_relative_dep "$macos_dir/murlyka" libsherpa-onnx-c-api.dylib
    check_relative_dep "$macos_dir/libsherpa-onnx-c-api.dylib" libonnxruntime.dylib
    version_out=$(env -u DYLD_LIBRARY_PATH "$macos_dir/murlyka" --version) || fail "$macos_dir/murlyka failed to run without DYLD_LIBRARY_PATH"
    [ "$version_out" = "murlyka $VERSION" ] || fail "unexpected --version output: $version_out (expected murlyka $VERSION)"
    printf '%s\n' "$version_out"
}

VERSION_OUT=$(verify_app "$STAGE") || exit 1

rm -f "$ZIP"
ditto -c -k --sequesterRsrc --keepParent "$STAGE" "$ZIP"

mkdir -p "$UNPACK_DIR"
ditto -x -k "$ZIP" "$UNPACK_DIR"
UNPACKED_APP="$UNPACK_DIR/$APP_NAME"
[ -d "$UNPACKED_APP" ] || fail "archive does not contain $APP_NAME"
UNPACKED_VERSION=$(verify_app "$UNPACKED_APP") || exit 1
[ "$UNPACKED_VERSION" = "murlyka $VERSION" ] || fail "unexpected unpacked --version output: $UNPACKED_VERSION"

printf '%s\n' "$UNPACKED_VERSION"
printf 'packaged %s\n' "$ZIP"
