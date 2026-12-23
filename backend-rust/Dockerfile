# syntax=docker/dockerfile:1
#
# Build context: app-sandbox/backend-rust. Shared libraries and generated platform contracts
# come as named build contexts matching the repository layout:
#   docker build \
#     --build-context contracts=../../dim-platform/proto-contracts \
#     --build-context dim-auth=../../dim-platform/libs/dim-auth-rust \
#     --build-context dim-ws=../../dim-platform/libs/dim-ws-rust \
#     --build-context dim-fast=../../dim-platform/libs/dim-fast-rust \
#     -t sandbox-rust .
#
# Recipe: cargo-chef for dependency caching, tests during the build, static musl binary in scratch.
FROM rust:1-bookworm AS chef
RUN apt-get update \
    && apt-get install -y --no-install-recommends musl-tools musl-dev pkg-config \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-unknown-linux-musl \
    && cargo install cargo-chef --locked
ENV CC_x86_64_unknown_linux_musl=musl-gcc
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_LINKER=musl-gcc
ENV CARGO_TARGET_X86_64_UNKNOWN_LINUX_MUSL_RUSTFLAGS="-C target-feature=+crt-static -C relocation-model=static"

# Mirror the repository paths referenced from Cargo.toml (../../dim-platform/libs/* and ../../dim-platform/proto-contracts/gen/rust).
COPY --from=contracts gen/rust/Cargo.toml /work/dim-platform/proto-contracts/gen/rust/Cargo.toml
COPY --from=contracts gen/rust/src /work/dim-platform/proto-contracts/gen/rust/src
COPY --from=dim-auth Cargo.toml /work/dim-platform/libs/dim-auth-rust/Cargo.toml
COPY --from=dim-auth src /work/dim-platform/libs/dim-auth-rust/src
COPY --from=dim-ws Cargo.toml /work/dim-platform/libs/dim-ws-rust/Cargo.toml
COPY --from=dim-ws src /work/dim-platform/libs/dim-ws-rust/src
COPY --from=dim-fast Cargo.toml /work/dim-platform/libs/dim-fast-rust/Cargo.toml
COPY --from=dim-fast src /work/dim-platform/libs/dim-fast-rust/src
WORKDIR /work/app-sandbox/backend-rust

FROM chef AS plan
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS deps
COPY --from=plan /work/app-sandbox/backend-rust/recipe.json recipe.json
RUN cargo chef cook --release --target x86_64-unknown-linux-musl --recipe-path recipe.json

FROM deps AS test
COPY Cargo.toml Cargo.lock ./
COPY crates ./crates
# Run the full workspace test suite on the host target (Postgres contract tests skip when SANDBOX_TEST_DATABASE_URL is unset).
RUN cargo test --workspace

FROM test AS build
RUN cargo build --release --target x86_64-unknown-linux-musl --bin sandbox-rust

FROM scratch
COPY --from=build /work/app-sandbox/backend-rust/target/x86_64-unknown-linux-musl/release/sandbox-rust /sandbox-rust
ENV SANDBOX_LISTEN=0.0.0.0:8102
USER 65532:65532
EXPOSE 8102
ENTRYPOINT ["/sandbox-rust"]
