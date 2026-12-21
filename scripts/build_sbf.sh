#!/usr/bin/env bash
set -euo pipefail
export PATH="$HOME/.cargo/bin:$HOME/.local/share/solana/install/active_release/bin:$PATH"

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEPLOY_DIR="$ROOT/target/deploy"
mkdir -p "$DEPLOY_DIR"

TOOLS_VER="${SBF_TOOLS_VERSION:-v1.59}"

echo "=== Building perps-callee-verifier (SBF, platform-tools $TOOLS_VER) ==="
cargo-build-sbf --tools-version "$TOOLS_VER" --manifest-path "$ROOT/programs/perps-callee-verifier/Cargo.toml" --sbf-out-dir "$DEPLOY_DIR"

echo "=== Building perps-cpi-pinocchio (SBF, platform-tools $TOOLS_VER) ==="
cargo-build-sbf --tools-version "$TOOLS_VER" --manifest-path "$ROOT/programs/perps-cpi-pinocchio/Cargo.toml" --sbf-out-dir "$DEPLOY_DIR"

echo "=== Building perps-guard (SBF, platform-tools $TOOLS_VER) ==="
cargo-build-sbf --tools-version "$TOOLS_VER" --manifest-path "$ROOT/programs/perps-guard/Cargo.toml" --sbf-out-dir "$DEPLOY_DIR"

echo "=== Building jlp-nav-arb (SBF, platform-tools $TOOLS_VER) ==="
cargo-build-sbf --tools-version "$TOOLS_VER" --manifest-path "$ROOT/programs/jlp-nav-arb/Cargo.toml" --sbf-out-dir "$DEPLOY_DIR"

echo "=== Building perps-cpi-anchor (SBF, platform-tools $TOOLS_VER) ==="
cargo-build-sbf --tools-version "$TOOLS_VER" --manifest-path "$ROOT/programs/perps-cpi-anchor/Cargo.toml" --sbf-out-dir "$DEPLOY_DIR"

echo "=== Built SBF ELF sizes ==="
ls -la "$DEPLOY_DIR"/*.so
