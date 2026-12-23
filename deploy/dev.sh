#!/usr/bin/env bash
# The development processes of app-sandbox, started by dim-infra/scripts/dev.sh from the application folder.
# The platform addresses, the topic secret and the database URL come in DIM_* variables.
set -euo pipefail

cd "$(dirname "$0")/.."

out="${DIM_BUILD_DIR:-$(cd .. && pwd)/.cache}/app-sandbox"

pids=()
cleanup() {
  trap - INT TERM EXIT
  for pid in "${pids[@]}"; do
    kill "$pid" 2>/dev/null || true
  done
  wait 2>/dev/null || true
}
trap cleanup INT TERM EXIT

run() {
  local dir="$1"
  shift
  (cd "$dir" && exec "$@") &
  pids+=($!)
}

# A fresh clone has neither the generated code nor the packages.
if [ ! -d backend-go/gen ] || [ ! -d frontend/src/gen ]; then
  (cd proto && buf generate)
fi
[ -d frontend/node_modules ] || (cd frontend && npm ci)

# Go backend: HTTP/Connect/gRPC h2c/WS on 8100, WebTransport UDP on 8101.
run backend-go env \
  SANDBOX_LISTEN=127.0.0.1:8100 \
  SANDBOX_WS_PUBLIC_URL=wss://app-sandbox.localhost/api/go/draw/ws \
  SANDBOX_WT_PUBLIC_URL=https://127.0.0.1:8101/draw/wt \
  SANDBOX_WT_LISTEN=127.0.0.1:8101 \
  PEER_GRPC_URL=http://127.0.0.1:8102 \
  SSO_ISSUER="$DIM_SSO_ISSUER" SSO_JWKS_URL="$DIM_SSO_JWKS_URL" \
  WS_COMMON_GRPC_URL="$DIM_WS_GRPC_URL" WS_TOPIC_HMAC_SECRET="$DIM_TOPIC_SECRET" \
  SANDBOX_DATABASE_URL="$DIM_DATABASE_URL" \
  go run ./cmd/sandbox
# Rust backend: HTTP/Connect/gRPC h2c/WS on 8102, WebTransport UDP on 8103.
run backend-rust env \
  SANDBOX_LISTEN=127.0.0.1:8102 \
  SANDBOX_WS_PUBLIC_URL=wss://app-sandbox.localhost/api/rust/draw/ws \
  SANDBOX_WT_PUBLIC_URL=https://127.0.0.1:8103/draw/wt \
  SANDBOX_WT_LISTEN=127.0.0.1:8103 \
  PEER_GRPC_URL=http://127.0.0.1:8100 \
  SSO_ISSUER="$DIM_SSO_ISSUER" SSO_JWKS_URL="$DIM_SSO_JWKS_URL" \
  WS_COMMON_GRPC_URL="$DIM_WS_GRPC_URL" WS_TOPIC_HMAC_SECRET="$DIM_TOPIC_SECRET" \
  SANDBOX_DATABASE_URL="$DIM_DATABASE_URL" \
  CARGO_TARGET_DIR="$out/backend-rust" \
  cargo run --bin sandbox-rust
run frontend npm run dev -- --port 15173 --strictPort

wait
