# syntax=docker/dockerfile:1
FROM rust:1.99.1-slim-trixie AS builder

ARG NAME=reearth-flow
WORKDIR /usr/src/${NAME}

ENV DEBIAN_FRONTEND=noninteractive \
    LC_CTYPE=ja_JP.utf8 \
    LANG=ja_JP.utf8

RUN  \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    --mount=type=cache,target=/var/cache/apt,sharing=locked \
    apt-get update && apt-get install -y \
    ca-certificates \
    locales \
    git \
    build-essential \
    gcc \
    g++ \
    cmake \
    make \
    libc-dev \
    # Required libraries
    libssl-dev \
    pkg-config \
    clang \
    libdbus-1-dev \
    libproj-dev \
    sqlite3

RUN echo "ja_JP UTF-8" > /etc/locale.gen && locale-gen

# The commit the worker reports as build metadata on its version, passed in by CI because
# the build context has no .git, and declared here so it changes no earlier layer.
# Without it the worker reports the plain release version, so every such build since the
# last release shares one version and one intermediate-data view cache key.
ARG REEARTH_FLOW_ENGINE_COMMIT

RUN \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/src/${NAME}/target \
    --mount=type=bind,source=Cargo.toml,target=Cargo.toml \
    --mount=type=bind,source=Cargo.lock,target=Cargo.lock \
    --mount=type=bind,source=runtime,target=runtime \
    --mount=type=bind,source=cli,target=cli \
    --mount=type=bind,source=schema,target=schema \
    --mount=type=bind,source=testing/plateau-tiles-test,target=testing/plateau-tiles-test \
    --mount=type=bind,source=testing/workflow-tests,target=testing/workflow-tests \
    --mount=type=bind,source=worker,target=worker \
    cargo build --package reearth-flow-worker --bin reearth-flow-worker --bin reearth-flow-worker-server --release && \
    mv target/release/reearth-flow-worker /tmp/reearth-flow-worker && \
    mv target/release/reearth-flow-worker-server /tmp/reearth-flow-worker-server

FROM debian:trixie-slim

RUN \
    --mount=type=cache,target=/var/lib/apt,sharing=locked \
    --mount=type=cache,target=/var/cache/apt,sharing=locked \
    apt-get update && \
    apt-get install -y \
    ca-certificates \
    python3 \
    libtiff6 \
    libstdc++6 && \
    rm -rf /var/lib/apt/lists/*

COPY --chmod=0755 --from=builder /tmp/reearth-flow-worker /bin
COPY --chmod=0755 --from=builder /tmp/reearth-flow-worker-server /bin
RUN mkdir -p /work

CMD [ "/bin/reearth-flow-worker" ]
