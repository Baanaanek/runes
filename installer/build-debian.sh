#!/usr/bin/env bash
# Builds a self-contained Linux x86_64 tarball for Debian/Ubuntu.
set -euo pipefail

cd "$(dirname "$0")/.."
cargo build --release

version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)
stage="dist/runes-${version}-linux-x86_64"
rm -rf "$stage"
mkdir -p "$stage"
install -m 0755 target/release/runes "$stage/runes"
install -m 0644 installer/runes.desktop "$stage/runes.desktop"
install -m 0644 README.md LICENSE "$stage/"
# Licenses of the fonts and icons embedded in the binary.
mkdir -p "$stage/licenses"
install -m 0644 assets/fonts/Inter-OFL.txt assets/fonts/Lucide-LICENSE.txt \n  assets/fonts/NotoEmoji-OFL.txt "$stage/licenses/"

tar -C dist -czf "$stage.tar.gz" "$(basename "$stage")"
echo "Wrote $stage.tar.gz"