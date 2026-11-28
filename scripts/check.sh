#!/usr/bin/env bash
# Runs the checks that work without the window: formatting, clippy, and tests
# with --no-default-features. Works on Linux, macOS, and WSL. Stops at the first failure.
#
# The window is checked by scripts/check.ps1 on Windows.

set -euo pipefail
cd "$(dirname "$0")/.."

step() { printf '\n== %s\n' "$1"; }

step "rust: formatting"
cargo fmt --check

step "rust: clippy without the window"
cargo clippy --no-default-features --all-targets -- -D warnings

step "rust: tests without the window"
cargo test --no-default-features --all-targets

printf '\nall checks passed\n'
