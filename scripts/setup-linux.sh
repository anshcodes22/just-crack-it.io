#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

MODE="${1:-}"

echo "==> OpenCluely V2 Linux (Ubuntu) Setup"

if ! command -v apt-get >/dev/null 2>&1; then
  echo "Error: This setup script targets Ubuntu / Debian (apt-get not found)." >&2
  exit 1
fi

echo "==> Installing Ubuntu system dependencies (Tauri v2, whisper.cpp, capture, OCR, audio, auto-type)..."
sudo apt-get update
sudo apt-get install -y \
  build-essential \
  curl \
  wget \
  file \
  pkg-config \
  cmake \
  clang \
  libclang-dev \
  libssl-dev \
  libwebkit2gtk-4.1-dev \
  libgtk-3-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libxdo-dev \
  pulseaudio-utils \
  gnome-screenshot \
  grim \
  scrot \
  tesseract-ocr \
  xdotool

if ! command -v cargo >/dev/null 2>&1; then
  echo "==> Installing Rust toolchain via rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
fi

if [ -f "$HOME/.cargo/env" ]; then
  # shellcheck disable=SC1091
  source "$HOME/.cargo/env"
fi

if ! command -v node >/dev/null 2>&1 || ! command -v npm >/dev/null 2>&1; then
  echo "Error: Node.js 22+ and npm are required. Install via nvm or NodeSource before running this script." >&2
  exit 1
fi

echo "==> Installing npm dependencies..."
npm install

echo "==> Running frontend checks & tests..."
npm run check
npm test

echo "==> Running Rust unit tests..."
cargo test --manifest-path src-tauri/Cargo.toml --lib

case "$MODE" in
  --run|--dev)
    echo "==> Launching OpenCluely V2 (Linux dev mode)..."
    npm run tauri:dev:linux
    ;;
  --build)
    echo "==> Building Linux .deb & .AppImage packages..."
    npm run tauri:build:linux
    ;;
  *)
    echo ""
    echo "Linux Ubuntu setup complete! Run:"
    echo "  npm run tauri:dev:linux    # Launch desktop app in dev mode"
    echo "  npm run tauri:build:linux  # Build .deb and .AppImage installers"
    ;;
esac
