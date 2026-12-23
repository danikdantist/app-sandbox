# app-sandbox

The reference application and playground of the Dim platform: SSO, Connect RPC, calls between Go and Rust,
ws-common, the fast transport, Postgres and thin images. It is not a template yet. Pages, modules and boundary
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

```sh
cd ../dim-infra
task app:add -- ../app-sandbox/deploy
task up
task dev                 # https://app-sandbox.localhost
```

Needs [Buf](https://buf.build/docs/installation) with `protoc-gen-go`, `protoc-gen-connect-go`, `protoc-gen-es`
(for `task gen` also `protoc-gen-buffa`, `protoc-gen-buffa-packaging`, `protoc-gen-connect-rust`) on `PATH`.

```sh
task gen     # buf generate from proto/
task test    # gen, lint, Go and Rust tests, frontend tests and build
task build   # gen, then both binaries and the frontend bundle
task lint    # module boundaries (depguard) and clippy
```

`task backend-test` takes the Postgres of the local stack (`127.0.0.1:55432`) and creates a database per test.
Without `SANDBOX_TEST_DATABASE_URL` the Postgres contract tests are skipped.

## Generated code

`backend-go/gen` and `frontend/src/gen` are not committed: `task gen` and the Docker builds create them.
`backend-rust/crates/sandbox-proto/src/generated` is committed, because the Rust image does not run buf.

## Settings

Backends read `SANDBOX_*`, `SSO_*`, `WS_COMMON_GRPC_URL`, `WS_TOPIC_HMAC_SECRET` and `PEER_GRPC_URL`; the page
reads `/config.json`. `VITE_CONNECT_BINARY` (`false` in development, `true` in production) picks the Connect codec
at Vite start or build. `GET /healthz` and `GET /readyz` are on the backend address, not behind Caddy.

## Production

The application is not meant for the production server. Temporarily it may run there to check near-production
conditions (decision 24); remove it with `scripts/app.sh remove app-sandbox` when real applications arrive.

Build output goes to `${DIM_BUILD_DIR:-../.cache}/app-sandbox/<component>/`, not into this repository.

