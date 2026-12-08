#!/bin/sh
# Installs the `otot` CLI. Usage:
#   curl -fsSL https://raw.githubusercontent.com/samjoch/otot/main/install.sh | sh
set -eu

REPO="${OTOT_REPO:-https://github.com/samjoch/otot}"

if ! command -v cargo >/dev/null 2>&1; then
  echo "otot: Rust's cargo is required. Install it with:" >&2
  echo "  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh" >&2
  exit 1
fi

echo "Installing otot from $REPO ..."
cargo install --git "$REPO" --locked --force

echo
echo "Installed: $(command -v otot || echo "$HOME/.cargo/bin/otot")"
echo "Put your secrets in a folder (one file per account), then add to your shell rc:"
echo "  export OTOT_DIR=\"\$HOME/.otot\""
