#!/usr/bin/env bash
# Tests which parts task check selects for this repository (check.parts), on copies of it and the platform.
set -euo pipefail
cd "$(dirname "$0")/.."
. ../dim-platform/scripts/check-cases.sh
copy ../dim-platform dim-platform
copy . app-sandbox

a=app-sandbox
p=dim-platform
go=$a/backend-go rust=$a/backend-rust web=$a/frontend

expect "nothing changed" $a "" true
expect "a Go module" $a "$go" "echo // >>$a/backend-go/internal/modules/hello/hello.go"
expect "a Rust module" $a "$rust" "echo // >>$a/backend-rust/crates/module-hello/src/lib.rs"
expect "a frontend file" $a "$web" "echo // >>$a/frontend/src/main.tsx"
expect "a contract" $a "$a/proto $go $rust $web" "echo // >>\$(ls $a/proto/sandbox/hello/v1/*.proto)"
expect "a Go migration" $a "$go $rust" "echo >$a/backend-go/internal/platform/db/migrations/999_new.sql"
expect "a Rust migration" $a "$go $rust" "echo >$a/backend-rust/crates/platform-db/migrations/999_new.sql"
expect "a backend check script" $a "$go $rust $a/scripts" "echo '#' >>$a/scripts/check-migrations.sh"
expect "the deploy folder" $a "$a/proto $go $rust $web $a/scripts" "echo '#' >>$a/deploy/dev.sh"
expect "documentation" $a "" "echo >>$a/README.md"
expect "the Go fast transport" $a "$p/libs/dim-fast-go $go" "echo // >>$p/libs/dim-fast-go/go.mod"
expect "the TypeScript realtime client" $a "$p/libs/dim-rt $web" "echo ' ' >>$p/libs/dim-rt/package.json"
expect "the Rust token verifier" $a "$p/libs/dim-auth-rust $p/core-services/ws-common $rust" \
  "echo '#' >>$p/libs/dim-auth-rust/Cargo.toml"
expect "a platform service" $a "$p/core-services/sso" "echo ' ' >>$p/core-services/sso/ui/package.json"

echo "check.parts: $cases cases passed"
