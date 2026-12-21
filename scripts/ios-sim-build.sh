#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
export RUSTFLAGS="-C link-arg=-Wl,-sectcreate,__TEXT,__entitlements,$root/packaging/ios/simulator.entitlements"
cd "$root"
cargo build --bin zap-glass --target aarch64-apple-ios-sim --message-format=json |
  jq -r 'select(.executable != null and .target.name == "zap-glass") | .executable' | tail -1
