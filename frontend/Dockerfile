# syntax=docker/dockerfile:1
# The sandbox UI is static files. Nothing runs in production: the image only carries the files, and the
# deploy copies them to the disk that Caddy serves. Contracts are regenerated from proto in this build.
#
# Build from app-sandbox/ (the app root). Platform contracts and the browser realtime and fast-transport
# clients come as named contexts:
#   docker buildx build -f frontend/Dockerfile \
#     --build-context contracts=../dim-platform/proto-contracts \
#     --build-context dim-rt=../dim-platform/libs/dim-rt \
#     --build-context dim-fast-ts=../dim-platform/libs/dim-fast-ts \
#     --target dist -t <registry>/sandbox-web:<tag> .

FROM node:26-bookworm AS buf
ARG BUF_VERSION=1.50.0
RUN curl -sSL "https://github.com/bufbuild/buf/releases/download/v${BUF_VERSION}/buf-Linux-x86_64" \
      -o /usr/local/bin/buf && chmod +x /usr/local/bin/buf \
 && npm install -g @bufbuild/protoc-gen-es@2.17.0

FROM buf AS gen
WORKDIR /src
COPY proto/ proto/
# out paths are relative to proto/ (same as the committed buf.gen.yaml).
RUN printf '%s\n' \
  'version: v2' \
  'clean: true' \
  'plugins:' \
  '  - local: protoc-gen-es' \
  '    out: ../frontend/src/gen' \
  '    opt: target=ts' \
  > proto/buf.gen.yaml \
 && mkdir -p frontend/src/gen \
 && (cd proto && buf generate)

FROM node:26-bookworm AS build
# Vite inlines VITE_* at build time. Default matches .env.production (binary Connect).
ARG VITE_CONNECT_BINARY=true
ENV VITE_CONNECT_BINARY=$VITE_CONNECT_BINARY
# package.json links @dim/contracts, @dim/rt and @dim/fast with the same relative layout as the repository.
# Only the sources: the context also holds node_modules/ of the developer's machine.
COPY --from=contracts gen/ts/package.json gen/ts/tsconfig.json /work/dim-platform/proto-contracts/gen/ts/
COPY --from=contracts gen/ts/dim /work/dim-platform/proto-contracts/gen/ts/dim
COPY --from=dim-rt package.json /work/dim-platform/libs/dim-rt/
COPY --from=dim-rt src /work/dim-platform/libs/dim-rt/src
COPY --from=dim-rt vitest.config.ts tsconfig.json /work/dim-platform/libs/dim-rt/
COPY --from=dim-fast-ts package.json /work/dim-platform/libs/dim-fast-ts/
COPY --from=dim-fast-ts src /work/dim-platform/libs/dim-fast-ts/src
COPY --from=dim-fast-ts vitest.config.ts tsconfig.json /work/dim-platform/libs/dim-fast-ts/
WORKDIR /work/app-sandbox/frontend
COPY frontend/package.json frontend/package-lock.json ./
RUN --mount=type=cache,target=/root/.npm npm ci
COPY frontend/ ./
COPY --from=gen /src/frontend/src/gen ./src/gen
ENV DIM_BUILD_DIR=/out
RUN npm test && npm run build

FROM scratch AS dist
# The files live in /www: the root of a container always gets empty system folders (dev, proc, sys), and a deploy copies only /www.
COPY --from=build /out/app-sandbox/frontend/dist/ /www/
