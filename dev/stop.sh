#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

pkill -f 'dev/run.sh' 2>/dev/null || true
pkill -f 'cargo-watch watch -w crates' 2>/dev/null || true
pkill -x gateway 2>/dev/null || true
pkill -x catalog 2>/dev/null || true
pkill -x identity 2>/dev/null || true

echo "已停止 dev 服务"
