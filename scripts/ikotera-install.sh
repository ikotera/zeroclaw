#!/usr/bin/env bash
# Update the fork build of zeroclaw and install it to ~/.local/bin/zeroclaw.
# Usage: scripts/ikotera-install.sh [--no-pull]
# Env:   CARGO_TARGET_DIR (default: <repo>/target), ZEROCLAW_INSTALL_DIR (default: ~/.local/bin)
set -euo pipefail

repo="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
dest="${ZEROCLAW_INSTALL_DIR:-$HOME/.local/bin}"
cd "$repo"

if [ "$(git rev-parse --abbrev-ref HEAD)" != "main" ]; then
    echo "error: run this on the fork's main branch" >&2
    exit 1
fi
if [ "${1:-}" != "--no-pull" ]; then
    git pull --ff-only --tags origin main
fi

# macOS 27: stripped proc-macro dylibs fail to load ("mis-aligned LINKEDIT string pool").
export CARGO_PROFILE_RELEASE_STRIP="${CARGO_PROFILE_RELEASE_STRIP:-none}"
# Thin/fat LTO makes the release build much slower; the fork build does not need it.
export CARGO_PROFILE_RELEASE_LTO="${CARGO_PROFILE_RELEASE_LTO:-false}"

cargo build --release --bin zeroclaw
bin="${CARGO_TARGET_DIR:-$repo/target}/release/zeroclaw"

mkdir -p "$dest"
install -m 755 "$bin" "$dest/zeroclaw"
"$dest/zeroclaw" --version
