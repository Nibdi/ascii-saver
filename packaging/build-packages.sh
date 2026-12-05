#!/usr/bin/env bash
# Build the .deb and .rpm into target/. Needs cargo-deb and cargo-generate-rpm
# (cargo install cargo-deb cargo-generate-rpm --locked).
set -euo pipefail
cd "$(dirname "$0")/.."

if ! command -v cargo >/dev/null && [ -f "$HOME/.cargo/env" ]; then
    # shellcheck disable=SC1091
    . "$HOME/.cargo/env"
fi

# Desktop files with the installed command name instead of the placeholder.
pkg=target/pkg
rm -rf "$pkg"
mkdir -p "$pkg"
for f in packaging/asciiglow-*.desktop; do
    sed 's|@BIN@|asciiglow|' "$f" > "$pkg/$(basename "$f")"
done

cargo build --release --locked
# cargo-deb strips its own copy; the rpm tool wants an already stripped binary.
cp target/release/asciiglow "$pkg/asciiglow"
strip -s "$pkg/asciiglow"

rm -f target/debian/*.deb target/generate-rpm/*.rpm
cargo deb --no-build
cargo generate-rpm

echo
ls target/debian/*.deb target/generate-rpm/*.rpm
