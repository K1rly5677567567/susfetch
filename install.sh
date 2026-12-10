#!/usr/bin/env bash
# Build SUSfetch from source and install the binary.
set -euo pipefail

PREFIX="${PREFIX:-/usr/local}"
BIN_DIR="$PREFIX/bin"

if ! command -v cargo >/dev/null 2>&1; then
  echo "error: cargo not found. Install Rust first: https://rustup.rs" >&2
  exit 1
fi

cd "$(dirname "$0")"

cargo build --release --locked

if [ "$(id -u)" -eq 0 ]; then
  install -Dm755 target/release/susfetch "$BIN_DIR/susfetch"
else
  sudo install -Dm755 target/release/susfetch "$BIN_DIR/susfetch"
fi

echo "SUSFetch sustalled to $BIN_DIR/susfetch!"
