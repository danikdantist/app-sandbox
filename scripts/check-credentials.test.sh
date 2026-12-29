#!/usr/bin/env bash
# Tests check-credentials.sh on a small copy of the tree: the allowed files and one more file at a time.
set -euo pipefail
cd "$(dirname "$0")/.."
tree="$(mktemp -d)"
trap 'rm -rf "$tree"' EXIT
while read -r file; do
  mkdir -p "$tree/$(dirname "$file")"
  cp "$file" "$tree/$file"
done <<'FILES'
scripts/check-credentials.sh
backend-go/internal/api/bearer.go
backend-go/internal/adapters/peer/peer.go
backend-rust/crates/sandbox-api/src/bearer.rs
backend-rust/crates/adapter-peer/src/lib.rs
FILES

# expect passes|refused FILE CODE
expect() {
  local got=passes
  mkdir -p "$tree/$(dirname "$2")"
  printf '%s\n' "$3" >"$tree/$2"
  "$tree/scripts/check-credentials.sh" >/dev/null 2>&1 || got=refused
  rm "$tree/$2"
  if [ "$got" != "$1" ]; then
    echo "check-credentials.sh: $2 with '$3' $got, want $1" >&2
    exit 1
  fi
}

handler=backend-go/internal/api/chat.go
module=backend-rust/crates/module-relay/src/lib.rs
expect passes "$handler" 'h.module.AuthorizeTopic(ctx, caller)'
expect refused "$handler" 'token := req.Header().Get("Authorization")'
expect refused "$handler" 'token := req.Header()["authorization"]'
expect refused "$handler" 'user, password, ok := r.BasicAuth()'
expect refused "$handler" 'r.SetBasicAuth(user, password)'
expect passes "$module" 'pub async fn authorize_topic(&self) {}'
expect refused "$module" 'headers.get(http::header::AUTHORIZATION)'
expect refused "$module" 'client.get(url).basic_auth(user, None::<&str>)'
expect refused "$module" 'client.get(url).bearer_auth(token)'
expect passes backend-go/internal/api/chat_test.go 'req.Header().Set("Authorization", token)'
expect passes backend-go/test/blackbox/chat_test.go 'req.Header().Set("Authorization", token)'
expect passes backend-rust/crates/sandbox-app/tests/chat.rs 'options.with_header(AUTHORIZATION, token)'
