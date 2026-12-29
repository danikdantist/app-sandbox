#!/usr/bin/env bash
# The release images of app-sandbox, built by dim-infra/scripts/build-images.sh.
#   sandbox       the Go API; distroless, no shell
#   sandbox-rust  the Rust API; musl, FROM scratch
#   sandbox-web   the static files; a scratch image that only carries files
set -euo pipefail

app="$(cd "$(dirname "$0")/.." && pwd)"
. "${DIM_BUILD_LIB:?run through dim-infra/scripts/build-images.sh}"
contracts="${DIM_PLATFORM_DIR:?}/proto-contracts"
libs="$DIM_PLATFORM_DIR/libs"

# The Go and frontend Dockerfiles need proto/ in the context, so their build root is the application folder.
build sandbox "$app" -f "$app/backend-go/Dockerfile" \
  --build-context "contracts=$contracts" --build-context "dim-auth=$libs/dim-auth-go" \
  --build-context "dim-ws=$libs/dim-ws" --build-context "dim-fast=$libs/dim-fast-go"
build sandbox-rust "$app/backend-rust" \
  --build-context "contracts=$contracts" --build-context "dim-auth=$libs/dim-auth-rust" \
  --build-context "dim-ws=$libs/dim-ws-rust" --build-context "dim-fast=$libs/dim-fast-rust"
build sandbox-web "$app" -f "$app/frontend/Dockerfile" --target dist \
  --build-context "contracts=$contracts" --build-context "dim-rt=$libs/dim-rt" --build-context "dim-fast-ts=$libs/dim-fast-ts"
