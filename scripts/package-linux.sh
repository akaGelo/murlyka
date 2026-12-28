#!/bin/sh
# Stages the Linux x86_64 release archive with bundled sherpa-onnx libraries.
# Usage: scripts/package-linux.sh [SHERPA_ONNX_LIB_DIR]
set -eu

ROOT=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
LIB_DIR="${1:-${SHERPA_ONNX_LIB_DIR:-}}"
BIN="$ROOT/target/release/murlyka"
DIST="$ROOT/dist"
STAGE_NAME="murlyka-x86_64-unknown-linux-gnu"
STAGE="$DIST/$STAGE_NAME"
TARBALL="$DIST/$STAGE_NAME.tar.gz"

fail() {
    printf 'package-linux: %s\n' "$1" >&2
    exit 1
}

[ -n "$LIB_DIR" ] || fail "set SHERPA_ONNX_LIB_DIR or pass the sherpa lib directory as the first argument"
[ -d "$LIB_DIR" ] || fail "sherpa lib directory not found: $LIB_DIR"
[ -f "$LIB_DIR/libsherpa-onnx-c-api.so" ] || fail "missing $LIB_DIR/libsherpa-onnx-c-api.so"
[ -f "$LIB_DIR/libonnxruntime.so" ] || fail "missing $LIB_DIR/libonnxruntime.so"
[ -f "$BIN" ] || fail "missing $BIN; build it first with: cargo build --release --locked --features sherpa"
for doc in LICENSE THIRD_PARTY.md README.md; do
    [ -f "$ROOT/$doc" ] || fail "missing $ROOT/$doc"
done
[ -d "$ROOT/LICENSES" ] || fail "missing $ROOT/LICENSES"

rm -rf "$STAGE"
mkdir -p "$STAGE"
install -m 0755 "$BIN" "$STAGE/murlyka"
install -m 0755 "$LIB_DIR/libsherpa-onnx-c-api.so" "$STAGE/libsherpa-onnx-c-api.so"
install -m 0755 "$LIB_DIR/libonnxruntime.so" "$STAGE/libonnxruntime.so"
install -m 0644 "$ROOT/LICENSE" "$STAGE/LICENSE"
install -m 0644 "$ROOT/THIRD_PARTY.md" "$STAGE/THIRD_PARTY.md"
install -m 0644 "$ROOT/README.md" "$STAGE/README.md"
cp -R "$ROOT/LICENSES" "$STAGE/LICENSES"

if command -v patchelf >/dev/null 2>&1; then
    patchelf --set-rpath '$ORIGIN' "$STAGE/murlyka"
    patchelf --set-rpath '$ORIGIN' "$STAGE/libsherpa-onnx-c-api.so"
    patchelf --set-rpath '$ORIGIN' "$STAGE/libonnxruntime.so"
fi

command -v readelf >/dev/null 2>&1 || fail "readelf is required to verify bundled library paths"
check_origin_rpath() {
    if ! readelf -d "$1" | grep -E '\((RUNPATH|RPATH)\).*\$ORIGIN' >/dev/null; then
        fail "$1 does not carry a \$ORIGIN runpath"
    fi
}
check_origin_rpath "$STAGE/murlyka"
check_origin_rpath "$STAGE/libsherpa-onnx-c-api.so"

VERSION_OUT=$(env -u LD_LIBRARY_PATH "$STAGE/murlyka" --version) || fail "staged binary failed to run without LD_LIBRARY_PATH"
case "$VERSION_OUT" in
    "murlyka "*) ;;
    *) fail "unexpected --version output: $VERSION_OUT" ;;
esac

tar -czf "$TARBALL" -C "$DIST" "$STAGE_NAME"
(cd "$DIST" && sha256sum "$STAGE_NAME.tar.gz" > SHA256SUMS)

printf '%s\n' "$VERSION_OUT"
printf 'packaged %s\n' "$TARBALL"
printf 'checksums %s\n' "$DIST/SHA256SUMS"
