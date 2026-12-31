#!/bin/sh
# Builds antrod inside an old Debian, so the binary runs on Ubuntu 22.04 and newer whatever
# this machine runs. Prints the path of the binary.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
out="$root/src-tauri/target/server"
mkdir -p "$out/registry"
docker run --rm \
    --user "$(id -u):$(id -g)" \
    -e CARGO_HOME=/out/registry -e CARGO_TARGET_DIR=/out/build -e HOME=/tmp \
    -v "$root/src-tauri:/src:ro" -v "$out:/out" -w /src \
    rust:1-bullseye \
    cargo build --release --locked --no-default-features --features server --bin antrod >&2
echo "$out/build/release/antrod"
