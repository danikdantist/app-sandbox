#!/usr/bin/env bash
# Both runtimes record a migration by filename in the same database. Check the
# embedded inputs before either one gets to decide which SQL runs first.
set -euo pipefail
cd "$(dirname "$0")/.."
go=backend-go/internal/platform/db/migrations
rust=backend-rust/crates/platform-db
shopt -s nullglob
files=("$go"/*.sql)
other=("$rust"/migrations/*.sql)
if (( ! ${#files[@]} || ${#files[@]} != ${#other[@]} )); then
  echo "Go and Rust must have the same non-empty set of SQL migrations" >&2
  exit 1
fi
for file in "${files[@]}"; do
  cmp "$file" "$rust/migrations/${file##*/}"
done
# Go embeds the glob. Rust lists its inputs explicitly, in execution order.
export LC_ALL=C
diff -u <(printf '%s\n' "${files[@]##*/}" | sort) \
  <(sed -n 's|.*filename: "\([^"]*\.sql\)",.*|\1|p' "$rust/src/lib.rs")
diff -u <(printf '%s\n' "${files[@]##*/}" | sort) \
  <(sed -n 's|.*sql: include_str!("../migrations/\([^"]*\.sql\)").*|\1|p' "$rust/src/lib.rs")
