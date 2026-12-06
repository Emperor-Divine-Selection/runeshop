#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

if ss -ltn 2>/dev/null | grep -qE ':(8080|50051|50052)( |$)'; then
  echo "端口已被占用（8080 / 50051 / 50052）" >&2
  echo "先运行 ./dev/stop.sh，或停掉已有的 dev/run.sh" >&2
  exit 1
fi

pids=()

cleanup() {
  trap - EXIT INT TERM
  for pid in "${pids[@]:-}"; do
    kill "$pid" 2>/dev/null || true
  done
  wait || true
}
trap cleanup EXIT INT TERM

wait_port() {
  local port="$1"
  local name="$2"
  for _ in $(seq 1 60); do
    if ss -ltn 2>/dev/null | grep -q ":$port"; then
      echo "$name 已监听 :$port"
      return 0
    fi
    sleep 1
  done
  echo "$name 没有在 :$port 启动" >&2
  return 1
}

./dev/identity.sh &
pids+=($!)
wait_port 50051 identity

./dev/catalog.sh &
pids+=($!)
wait_port 50052 catalog

./dev/gateway.sh &
pids+=($!)
wait_port 8080 gateway

wait
