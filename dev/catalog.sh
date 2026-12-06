#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

exec cargo watch \
  -w crates/catalog \
  -w crates/common \
  -w crates/media \
  -w proto/catalog.proto \
  -w Cargo.toml \
  -w Cargo.lock \
  -x 'run -q -p catalog'
