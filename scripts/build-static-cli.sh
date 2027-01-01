#!/bin/sh
# Build the standalone Linux x86-64 CLI with Rust's bundled linker.
set -eu
cd "$(dirname "$0")/.."
target=x86_64-unknown-linux-musl
out=${CARGO_TARGET_DIR:-target}
if [ ! -d "$(rustc --print target-libdir --target "$target")" ]; then
    echo "Install the Rust target first: rustup target add $target" >&2
    exit 1
fi
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER="${CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER:-rust-lld}"
cargo build --release --locked --no-default-features --target "$target" --target-dir "$out"
install -m 755 "$out/$target/release/sonara" "$out/sonara-cli-linux-x86_64"
echo "$out/sonara-cli-linux-x86_64"
