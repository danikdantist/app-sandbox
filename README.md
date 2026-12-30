# app-sandbox

The optional technology showcase for Dim explores SSO, Connect RPC, calls between Go and Rust,
ws-common, the fast transport, Postgres and thin images. One SPA exercises two complete, independently buildable and runnable implementations.
They deliberately share API contracts and a database schema. A [new product](../dim-platform/docs/new-app.md)
can start with a single backend and its own SPA. Pages, modules and boundary
rules: [docs/sandbox.md](docs/sandbox.md) (Russian).

| Path | What |
|---|---|
| `proto/` | own contracts: `hello`, `relay`, `notify`, `room`, `chat`, `wscommon`, `draw` |
| `backend-go/` | Go API with the same modules; wiring in `internal/app`, settings in `internal/config` |
| `backend-rust/` | Rust backend with the same contracts (Cargo workspace, one crate per module) |
| `frontend/` | React + Vite: sign-in, `/go`, `/rust`, `/ws-common`, `/chat`, `/draw` |
| `deploy/` | how the infrastructure builds, runs and routes the application |

## Checkout

`dim-platform` (libraries and contracts) and `dim-infra` (the stack) must be cloned next to this folder.

## Start

Before starting a fresh checkout, install [Buf](https://buf.build/docs/installation) with `protoc-gen-go`, `protoc-gen-connect-go`, `protoc-gen-es`,
`protoc-gen-buffa`, `protoc-gen-buffa-packaging` and `protoc-gen-connect-rust` on `PATH`. A clean dev start generates missing bindings.

```sh
cd ../dim-infra
task app:add -- ../app-sandbox/deploy
task up
task dev                 # https://app-sandbox.localhost
```

Run the following in the app repository.

```sh
cd ~/dev/dim/app-sandbox
task dev     # same stack as dim-infra, after registration and task up
task gen     # buf generate from proto/
task backend-rust-check   # only whether the Rust backend compiles, faster than a restart
task check   # lint and test only what differs from master, here and in the platform
task test    # the complete check: gen, lint, Go and Rust tests, frontend tests and build
task build   # gen, then release binaries and the frontend bundle; for before a production release
task lint    # migration parity, credential access, module boundaries (depguard) and clippy
task migrations:check   # SQL parity only, no database or compilers required
```

`task dev` restarts a backend when its sources or a platform library it uses are saved
([restart on save](../dim-platform/docs/local-dev.md#restart-on-save)). `check.parts` lists what
`task check` runs ([quick check](../dim-platform/docs/local-dev.md#quick-check)).

Both backend test tasks use the local stack (`127.0.0.1:55432`) by default. For a separate test
cluster run `task test TEST_DATABASE_URL="$ADMIN_URL"` with a PostgreSQL URL that names the admin
database in the path. Task also inherits `TEST_DATABASE_URL` from the shell environment, so an
exported value overrides the local default. The test role needs permission to create databases. Each database test creates
and drops its own database. Direct Go and Rust tests skip database scenarios when
`SANDBOX_TEST_DATABASE_URL` is unset.

## Independent backends

Go embeds `backend-go/internal/platform/db/migrations/*.sql`. Rust embeds its own copies under
`backend-rust/crates/platform-db/migrations/` and lists them in `src/lib.rs`. Add identical filenames
and bytes in both folders and update the Rust list. `task lint` and `task test` compare them because
both runners record filenames in one migration table under the same advisory lock. Neither runtime
reads the other's sources. Keep already applied files immutable.

After generating Go bindings, run `go run ./cmd/sandbox` from backend-go or
`cargo run --bin sandbox-rust` from backend-rust with the environment described by
[deploy/dev.sh](deploy/dev.sh). Peer calls require the other service. Each image builds independently.

`cargo run` uses the default unoptimized Cargo `dev` profile for fast local compiles. Compare Go and Rust
speed, latency or memory only on `--release` builds (such as `task build` or the Docker images), following
the [Rust build profile rule](../dim-platform/docs/new-app.md#rust-build-profiles).

## Generated code

`backend-go/gen` and `frontend/src/gen` are not committed: `task gen` and the Docker builds create them.
`backend-rust/crates/sandbox-proto/src/generated` is committed, because the Rust image does not run buf.
`task gen` empties these folders before it writes, so a hand-written file placed in one is deleted.

## Settings

Backends read `SANDBOX_*`, `SSO_*`, `WS_COMMON_GRPC_URL`, `WS_TOPIC_HMAC_SECRET` and `PEER_GRPC_URL`; the page
reads `/config.json`. `VITE_CONNECT_BINARY` (`false` in development, `true` in production) picks the Connect codec
at Vite start or build. `GET /healthz` and `GET /readyz` are on the backend address, not behind Caddy.

## Lifecycle

Try hypotheses in `prototypes/`. A useful integration can be demonstrated here before a product
gets its own repository. A rejected hypothesis needs no app. This showcase is not meant for the production server. It may run there
temporarily to check near-production conditions ([decision 24](../dim-platform/docs/decisions.md)). Remove it
with `scripts/app.sh remove app-sandbox` in dim-infra when other applications arrive.
See the [build cache](../dim-platform/docs/build-cache.md) and the
[deployment contract](../dim-infra/docs/deploy-contract.md).
