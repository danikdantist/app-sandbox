#!/usr/bin/env bash
# The credential of a caller is known to two adapters per backend: the one that accepts a request and the one that
# sends the next request on behalf of the same caller. Any other code that names the Authorization header, or calls a
# library method that reads or writes it, is refused.
# Tests write the header as a client does, so they are not checked.
set -euo pipefail
cd "$(dirname "$0")/.."
allowed=(
  backend-go/internal/api/bearer.go
  backend-go/internal/adapters/peer/peer.go
  backend-rust/crates/sandbox-api/src/bearer.rs
  backend-rust/crates/adapter-peer/src/lib.rs
)
for file in "${allowed[@]}"; do
  if ! grep -qiw authorization "$file"; then
    echo "$file no longer uses the Authorization header: update $0" >&2
    exit 1
  fi
done
header='authorization|(set)?basicauth|basic_auth|bearer_auth'
found="$(grep -rniwE "$header" backend-go backend-rust/crates --include='*.go' --include='*.rs' \
  --exclude='*_test.go' --exclude-dir=gen --exclude-dir=generated --exclude-dir=test --exclude-dir=tests \
  --exclude-dir=target | grep -vF "$(printf '%s:\n' "${allowed[@]}")" || true)"
if [ -n "$found" ]; then
  echo "Only the sign-in adapter and the peer adapter may use the Authorization header:" >&2
  echo "$found" >&2
  exit 1
fi
