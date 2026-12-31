#!/usr/bin/env sh
# Antro installer and updater. Run it again to update.
#
#   curl -fsSL https://mnr73.github.io/antro/install.sh | sh               # desktop app
#   curl -fsSL https://mnr73.github.io/antro/install.sh | sh -s -- --server  # on a server
#
# Options (after `sh -s --` when piped):
#   --server           install antrod, the core without a window, as a systemd user service
#   --appimage         install the AppImage even where a .deb would do
#   --version vX.Y.Z   install that release instead of the latest
#
# Downloads are checked against the release's checksums.txt before anything is installed.
set -eu

REPO="mnr73/antro"
SERVER=0
APPIMAGE=0
VERSION=""

say() { printf '%s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }
have() { command -v "$1" >/dev/null 2>&1; }

while [ $# -gt 0 ]; do
  case "$1" in
    --server) SERVER=1; shift ;;
    --appimage) APPIMAGE=1; shift ;;
    --version) VERSION="${2:?--version needs a value}"; shift 2 ;;
    -h|--help) sed -n '2,13p' "$0" 2>/dev/null || true; exit 0 ;;
    *) echo "unknown option: $1" >&2; exit 2 ;;
  esac
done

if have curl; then
  fetch() { curl -fsSL "$1" -o "$2"; }
  fetch_stdout() { curl -fsSL "$1"; }
elif have wget; then
  fetch() { wget -qO "$2" "$1"; }
  fetch_stdout() { wget -qO- "$1"; }
else
  die "curl or wget is required"
fi
have sha256sum || die "'sha256sum' is required"

[ "$(uname -s)" = Linux ] || die "Linux only for now (on Windows, run this inside WSL2)"
case "$(uname -m)" in x86_64|amd64) ;; *) die "only x86_64 is built so far, not $(uname -m)" ;; esac

if [ -z "$VERSION" ]; then
  VERSION="$(fetch_stdout "https://api.github.com/repos/$REPO/releases/latest" \
    | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' | head -n 1)"
  [ -n "$VERSION" ] || die "no release found: https://github.com/$REPO/releases"
fi
case "$VERSION" in v[0-9]*.[0-9]*.[0-9]*) ;; *) die "bad version: $VERSION" ;; esac
NUMBER="${VERSION#v}"
# ANTRO_RELEASE_BASE is for testing the installer against files that are not published.
BASE="${ANTRO_RELEASE_BASE:-https://github.com/$REPO/releases/download/$VERSION}"

TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT INT TERM
# apt reads the package as its own unprivileged user
chmod 755 "$TMP"

# download <asset>: fetch it into $TMP and verify it
download() {
  say "Downloading $1..."
  fetch "$BASE/$1" "$TMP/$1" || die "download failed: $BASE/$1"
  [ -f "$TMP/checksums.txt" ] || fetch "$BASE/checksums.txt" "$TMP/checksums.txt" \
    || die "could not download checksums.txt"
  WANT="$(awk -v n="$1" '$2==n || $2=="*"n {print $1}' "$TMP/checksums.txt" | head -n 1)"
  [ -n "$WANT" ] || die "checksums.txt has no entry for $1"
  [ "$WANT" = "$(sha256sum "$TMP/$1" | awk '{print $1}')" ] \
    || die "checksum mismatch for $1: nothing was installed"
}

agents_note() {
  have claude || [ -x "$HOME/.local/bin/claude" ] || have opencode || [ -x "$HOME/.opencode/bin/opencode" ] \
    || say "Note: no agent CLI was found. Install Claude Code or OpenCode and sign in to it."
}

BIN="$HOME/.local/bin"
DATA="${XDG_DATA_HOME:-$HOME/.local/share}"

if [ "$SERVER" = 1 ]; then
  [ "$(id -u)" != 0 ] || say "Note: installing for root. Agents will run as root; a normal user is safer."
  CURRENT="$("$BIN/antrod" version 2>/dev/null | awk '{print $2}' || true)"
  if [ "$CURRENT" = "$NUMBER" ]; then
    say "antrod $NUMBER is already installed."
    exit 0
  fi
  download "antrod_${NUMBER}_linux_amd64.tar.gz"
  mkdir -p "$TMP/x"
  tar -xzf "$TMP/antrod_${NUMBER}_linux_amd64.tar.gz" -C "$TMP/x"
  "$TMP/x/antrod" version >/dev/null 2>&1 || die "antrod does not run on this system (needs glibc 2.31 or newer)"

  UNIT="${XDG_CONFIG_HOME:-$HOME/.config}/systemd/user/antrod.service"
  mkdir -p "$BIN" "$(dirname "$UNIT")"
  install -m 755 "$TMP/x/antrod" "$BIN/antrod.new"
  mv -f "$BIN/antrod.new" "$BIN/antrod"
  cp "$TMP/x/antrod.service" "$UNIT"

  if systemctl --user daemon-reload 2>/dev/null; then
    systemctl --user enable -q antrod
    systemctl --user restart antrod
    # without lingering the service stops when you log out
    if ! loginctl show-user "$(id -un)" -p Linger 2>/dev/null | grep -q yes; then
      loginctl enable-linger 2>/dev/null \
        || { have sudo && sudo loginctl enable-linger "$(id -un)"; } \
        || say "Run this so agents keep working after you log out: sudo loginctl enable-linger $(id -un)"
    fi
  else
    say "No systemd user session: antrod starts on the first connection and does not survive a reboot."
  fi
  say "Installed antrod $NUMBER."
  agents_note
  say "Next: sign in to each agent here (for example: claude auth login),"
  say "then add this server under Machines in Antro on your computer."
  exit 0
fi

if [ "$APPIMAGE" = 0 ] && have apt-get && have dpkg-query; then
  CURRENT="$(dpkg-query -W -f='${Version}' antro 2>/dev/null || true)"
  if [ "$CURRENT" = "$NUMBER" ]; then
    say "Antro $NUMBER is already installed."
    exit 0
  fi
  FILE="Antro_${NUMBER}_amd64.deb"
  download "$FILE"
  SUDO=""; [ "$(id -u)" = 0 ] || SUDO="sudo"
  $SUDO apt-get install -y "$TMP/$FILE"
else
  STAMP="$DATA/antro-appimage.version"
  if [ -x "$BIN/antro" ] && [ "$(cat "$STAMP" 2>/dev/null || true)" = "$NUMBER" ]; then
    say "Antro $NUMBER is already installed."
    exit 0
  fi
  FILE="Antro_${NUMBER}_amd64.AppImage"
  download "$FILE"
  download "antro.png"
  mkdir -p "$BIN" "$DATA/applications" "$DATA/icons/hicolor/256x256/apps"
  install -m 755 "$TMP/$FILE" "$BIN/.antro-new"
  mv -f "$BIN/.antro-new" "$BIN/antro"
  cp "$TMP/antro.png" "$DATA/icons/hicolor/256x256/apps/antro.png"
  cat > "$DATA/applications/antro.desktop" <<ENTRY
[Desktop Entry]
Type=Application
Name=Antro
Comment=Desktop workspace for AI coding agents
Exec="$BIN/antro"
Icon=antro
Categories=Development;
Terminal=false
ENTRY
  echo "$NUMBER" > "$STAMP"
  have fusermount || have fusermount3 || say "Note: AppImages need FUSE (Arch: fuse2, Fedora: fuse-libs)."
fi

say "Installed Antro $NUMBER. Open it from your applications menu or run: antro"
agents_note
say "Update later from Settings, or by running this command again."
