#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

exec cargo watch \
  -w crates/gateway \
  -w crates/common \
  -w proto \
  -w Cargo.toml \
  -w Cargo.lock \
  -s 'until cargo run -q -p gateway; do echo "[gateway] 启动失败，1 秒后重试" >&2; sleep 1; done'
