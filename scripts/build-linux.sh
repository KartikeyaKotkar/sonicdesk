#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
cargo build --locked --release
# GTK stays in the optional settings executable.
cc -Os -s -Wall -Wextra native/linux.c $(pkg-config --cflags --libs gtk+-3.0) \
  -o "${CARGO_TARGET_DIR:-target}/release/sonicdesk-settings"
