#!/bin/sh
# Installs the latest otot release binary. Usage:
#   curl -fsSL https://raw.githubusercontent.com/samjoch/otot/main/install.sh | sh
#
# Environment:
#   OTOT_INSTALL_DIR  where to put the binary (default: ~/.local/bin)
#   OTOT_VERSION      a release tag such as v0.1.0 (default: latest)
set -eu

REPO="samjoch/otot"
INSTALL_DIR="${OTOT_INSTALL_DIR:-$HOME/.local/bin}"
VERSION="${OTOT_VERSION:-latest}"

err() { echo "otot: $*" >&2; exit 1; }

os=$(uname -s)
arch=$(uname -m)
case "$os" in
  Darwin) os=apple-darwin ;;
  Linux)  os=unknown-linux-musl ;;
  *) err "unsupported OS: $os (build from source: cargo install --git https://github.com/$REPO)" ;;
esac
case "$arch" in
  arm64|aarch64) arch=aarch64 ;;
  x86_64|amd64)  arch=x86_64 ;;
  *) err "unsupported architecture: $arch" ;;
esac
target="$arch-$os"
asset="otot-$target.tar.gz"

if [ "$VERSION" = latest ]; then
  url="https://github.com/$REPO/releases/latest/download/$asset"
else
  url="https://github.com/$REPO/releases/download/$VERSION/$asset"
fi

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

echo "Downloading $asset ($VERSION) ..."
curl -fsSL "$url" -o "$tmp/$asset" || err "download failed: $url"
curl -fsSL "$url.sha256" -o "$tmp/$asset.sha256" || err "checksum download failed"

expected=$(cut -d' ' -f1 < "$tmp/$asset.sha256")
if command -v shasum >/dev/null 2>&1; then
  actual=$(shasum -a 256 "$tmp/$asset" | cut -d' ' -f1)
else
  actual=$(sha256sum "$tmp/$asset" | cut -d' ' -f1)
fi
[ "$expected" = "$actual" ] || err "checksum mismatch for $asset"

tar -xzf "$tmp/$asset" -C "$tmp"
mkdir -p "$INSTALL_DIR"
install -m 755 "$tmp/otot" "$INSTALL_DIR/otot"

echo "Installed: $INSTALL_DIR/otot"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) echo "Add it to your PATH:  export PATH=\"$INSTALL_DIR:\$PATH\"" ;;
esac
echo "Then put your secrets in a folder (one file per account) and set:"
echo "  export OTOT_DIR=\"\$HOME/.otot\""
