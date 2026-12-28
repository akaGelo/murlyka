#!/bin/sh
# Installs the latest Murlyka Linux x86_64 release into ~/.local (or
# $MURLYKA_INSTALL_PREFIX). Verifies the archive against SHA256SUMS.
set -eu

RELEASE_BASE="${MURLYKA_RELEASE_BASE:-https://github.com/akaGelo/murlyka/releases/latest/download}"
RELEASE_BASE="${RELEASE_BASE%/}"
ARCHIVE_NAME="murlyka-x86_64-unknown-linux-gnu"
ARCHIVE="$ARCHIVE_NAME.tar.gz"
CHECKSUMS="SHA256SUMS"

fail() {
    printf 'murlyka install: %s\n' "$1" >&2
    exit 1
}

os=$(uname -s)
[ "$os" = "Linux" ] || fail "unsupported operating system: $os (Linux is required)"

arch=$(uname -m)
case "$arch" in
    x86_64 | amd64) ;;
    *) fail "unsupported architecture: $arch (x86_64 is required)" ;;
esac

for tool in curl sha256sum tar awk; do
    command -v "$tool" >/dev/null 2>&1 || fail "required command not found: $tool"
done

if [ -n "${MURLYKA_INSTALL_PREFIX:-}" ]; then
    PREFIX="$MURLYKA_INSTALL_PREFIX"
elif [ -n "${HOME:-}" ]; then
    PREFIX="$HOME/.local"
else
    fail "HOME is not set; set MURLYKA_INSTALL_PREFIX to choose an install directory"
fi

TMP_DIR=$(mktemp -d "${TMPDIR:-/tmp}/murlyka-install.XXXXXX") || fail "cannot create a temporary directory"
STAGE_DIR=""
BACKUP_DIR=""
cleanup() {
    [ -z "$STAGE_DIR" ] || rm -rf "$STAGE_DIR"
    [ -z "$BACKUP_DIR" ] || rm -rf "$BACKUP_DIR"
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT HUP INT TERM

fetch() {
    url="$1"
    dest="$2"
    if ! curl -fsSL --retry 3 --connect-timeout 15 -o "$dest" "$url"; then
        fail "failed to download $url"
    fi
}

fetch "$RELEASE_BASE/$ARCHIVE" "$TMP_DIR/$ARCHIVE"
fetch "$RELEASE_BASE/$CHECKSUMS" "$TMP_DIR/$CHECKSUMS"

checksum_line=$(awk -v file="$ARCHIVE" '$2 == file || $2 == "*" file { print; exit }' "$TMP_DIR/$CHECKSUMS")
[ -n "$checksum_line" ] || fail "no checksum entry for $ARCHIVE in $CHECKSUMS"

if ! (cd "$TMP_DIR" && printf '%s\n' "$checksum_line" | sha256sum -c -); then
    fail "SHA256 verification failed for $ARCHIVE"
fi

if ! tar -xzf "$TMP_DIR/$ARCHIVE" -C "$TMP_DIR"; then
    fail "failed to extract $ARCHIVE"
fi
EXTRACTED="$TMP_DIR/$ARCHIVE_NAME"
[ -x "$EXTRACTED/murlyka" ] || fail "archive does not contain the murlyka binary"

LIB_DIR="$PREFIX/lib/murlyka"
BIN_DIR="$PREFIX/bin"
mkdir -p "$PREFIX/lib" "$BIN_DIR" || fail "cannot create directories under $PREFIX"

STAGE_DIR=$(mktemp -d "$PREFIX/lib/.murlyka-stage.XXXXXX") || fail "cannot create a staging directory under $PREFIX/lib"
cp -R "$EXTRACTED/." "$STAGE_DIR/" || fail "cannot stage files into $STAGE_DIR"
chmod 0755 "$STAGE_DIR/murlyka"
VERSION_OUT=$(env -u LD_LIBRARY_PATH "$STAGE_DIR/murlyka" --version) || fail "staged binary failed to start"

if [ -e "$LIB_DIR" ]; then
    BACKUP_DIR="$PREFIX/lib/.murlyka-old.$$"
    rm -rf "$BACKUP_DIR"
    mv "$LIB_DIR" "$BACKUP_DIR" || fail "cannot back up $LIB_DIR"
fi
if ! mv "$STAGE_DIR" "$LIB_DIR"; then
    if [ -n "$BACKUP_DIR" ]; then
        mv "$BACKUP_DIR" "$LIB_DIR" 2>/dev/null || true
        BACKUP_DIR=""
    fi
    fail "cannot install into $LIB_DIR"
fi
STAGE_DIR=""
if [ -n "$BACKUP_DIR" ]; then
    rm -rf "$BACKUP_DIR"
    BACKUP_DIR=""
fi

rm -f "$BIN_DIR/murlyka"
ln -s ../lib/murlyka/murlyka "$BIN_DIR/murlyka" || fail "cannot create symlink $BIN_DIR/murlyka"

printf '%s\n' "$VERSION_OUT"
printf 'Installed to %s\n' "$LIB_DIR"
printf 'Launcher: %s/murlyka\n' "$BIN_DIR"

case ":${PATH:-}:" in
    *":$BIN_DIR:"*) ;;
    *) printf 'Note: add %s to PATH, e.g. export PATH="%s:$PATH"\n' "$BIN_DIR" "$BIN_DIR" ;;
esac
