# The Rust server as a drop-in for the typesense/typesense image: port 8108, settings from the same
# TYPESENSE_* variables (TYPESENSE_API_KEY, TYPESENSE_DATA_DIR, TYPESENSE_ENABLE_CORS…), an entrypoint
# without arguments, and bash, grep and timeout for the compose healthcheck over /dev/tcp.
#
#   docker build --platform linux/amd64 -t typesense-rust:0.1.0 .
#   docker build --build-arg JOBS=4 …   (fewer parallel compile jobs on a busy machine)
#
# The build stage runs on the build machine's own architecture and cross-compiles to the target's, so an
# amd64 image builds at native speed on an arm64 Mac (no emulated compiler).

FROM --platform=$BUILDPLATFORM rust:1.100.1-trixie@sha256:81a87d0b3d296888fc77f27fa8cd09a17b211a77f029254cbd6e67d148ec4539 AS build
ARG TARGETARCH
ARG BUILDARCH
# librocksdb-sys generates its bindings with libclang; another target needs its gcc, g++ and libc.
RUN case "$TARGETARCH" in amd64) gnu=x86-64 ;; arm64) gnu=aarch64 ;; *) echo "unsupported $TARGETARCH"; exit 1 ;; esac \
    && cross="" \
    && if [ "$TARGETARCH" != "$BUILDARCH" ]; then cross="gcc-$gnu-linux-gnu g++-$gnu-linux-gnu libc6-dev-$TARGETARCH-cross"; fi \
    && apt-get update \
    && apt-get install -y --no-install-recommends clang libclang-dev $cross \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY . .
ARG JOBS=0
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target,id=typesense-rust-target-$TARGETARCH \
    case "$TARGETARCH" in amd64) arch=x86_64 ;; arm64) arch=aarch64 ;; esac \
    && triple=$arch-unknown-linux-gnu && tool=$arch-linux-gnu && var=$(echo $triple | tr a-z- A-Z_) \
    && rustup target add $triple \
    && export "CARGO_TARGET_${var}_LINKER=$tool-gcc" "CC_$(echo $triple | tr - _)=$tool-gcc" \
              "CXX_$(echo $triple | tr - _)=$tool-g++" "AR_$(echo $triple | tr - _)=$tool-ar" \
    && if [ "$JOBS" != 0 ]; then export CARGO_BUILD_JOBS=$JOBS; fi \
    && cargo build --release --locked -p ts-server --target $triple \
    && cp target/$triple/release/typesense-server /typesense-server \
    # The DWARF line tables (~480 MB with RocksDB and ONNX Runtime) go; the symbols stay for perf.
    && $tool-strip --strip-debug /typesense-server

FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
# Model downloads (models.typesense.org) go over HTTPS.
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates libicu76 \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /typesense-server /opt/typesense-server
EXPOSE 8108
ENTRYPOINT ["/opt/typesense-server"]
