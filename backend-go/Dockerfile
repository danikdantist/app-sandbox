# syntax=docker/dockerfile:1
# The sandbox API: regenerates Connect code from proto, runs tests, ships a static binary.
# Build from app-sandbox/ (the app root), so proto/ is in the context. Platform contracts and
# libraries come as named contexts:
#   docker build -f backend-go/Dockerfile \
#     --build-context contracts=../dim-platform/proto-contracts \
#     --build-context dim-auth=../dim-platform/libs/dim-auth-go \
#     --build-context dim-ws=../dim-platform/libs/dim-ws \
#     --build-context dim-fast=../dim-platform/libs/dim-fast-go \
#     -t sandbox .

FROM golang:1.27-bookworm AS buf
ARG BUF_VERSION=1.50.0
RUN curl -sSL "https://github.com/bufbuild/buf/releases/download/v${BUF_VERSION}/buf-Linux-x86_64" \
      -o /usr/local/bin/buf && chmod +x /usr/local/bin/buf \
 && go install google.golang.org/protobuf/cmd/protoc-gen-go@v1.36.12 \
 && go install connectrpc.com/connect/cmd/protoc-gen-connect-go@v1.21.1
ENV PATH="/go/bin:${PATH}"

FROM buf AS gen
WORKDIR /src
COPY proto/ proto/
# Only the Go plugins are needed for the backend image.
# out paths are relative to proto/ (same as the committed buf.gen.yaml).
RUN printf '%s\n' \
  'version: v2' \
  'clean: true' \
  'plugins:' \
  '  - local: protoc-gen-go' \
  '    out: ../backend-go/gen' \
  '    opt: paths=source_relative' \
  '  - local: protoc-gen-connect-go' \
  '    out: ../backend-go/gen' \
  '    opt: paths=source_relative' \
  > proto/buf.gen.yaml \
 && mkdir -p backend-go/gen \
 && (cd proto && buf generate)

FROM golang:1.27-bookworm AS deps
# go.mod replaces the platform modules with ../../dim-platform/…. From /work/app-sandbox/backend-go that is
# /work/dim-platform/…, the same layout as in the repository.
COPY --from=contracts gen/go /work/dim-platform/proto-contracts/gen/go
COPY --from=dim-auth / /work/dim-platform/libs/dim-auth-go/
COPY --from=dim-ws / /work/dim-platform/libs/dim-ws/
COPY --from=dim-fast / /work/dim-platform/libs/dim-fast-go/
WORKDIR /work/app-sandbox/backend-go
COPY backend-go/go.mod backend-go/go.sum ./
RUN --mount=type=cache,target=/go/pkg/mod go mod download

FROM deps AS build
COPY backend-go/ ./
COPY --from=gen /src/backend-go/gen ./gen
RUN --mount=type=cache,target=/go/pkg/mod --mount=type=cache,target=/root/.cache/go-build \
    go vet ./... && go test ./... && \
    CGO_ENABLED=0 go build -trimpath -ldflags="-s -w" -o /out/sandbox ./cmd/sandbox

FROM gcr.io/distroless/static-debian12:nonroot
COPY --from=build /out/sandbox /sandbox
ENTRYPOINT ["/sandbox"]
