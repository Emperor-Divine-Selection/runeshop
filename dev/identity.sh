#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

exec cargo watch \
  -w crates/identity \
  -w crates/common \
  -w crates/media \
  -w proto/identity.proto \
  -w Cargo.toml \
  -w Cargo.lock \
  -x 'run -q -p identity'
