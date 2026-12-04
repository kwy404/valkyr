# syntax=docker/dockerfile:1.7
#
# valkyr-server container image.
#
#   docker build -t valkyr-server .
#   docker run -p 7420:7420 -v valkyr-state:/var/lib/valkyr \
#     -v "$PWD/valkyr.toml:/etc/valkyr/valkyr.toml:ro" valkyr-server
#
# Multi arch with buildx: the builder stage always runs on the build
# machine's architecture and cross compiles for TARGETARCH, so no
# emulation is needed for arm64.

ARG RUST_VERSION=1

FROM --platform=$BUILDPLATFORM rust:${RUST_VERSION}-slim-bookworm AS build
ARG TARGETARCH
WORKDIR /src
RUN set -eux; \
    case "$TARGETARCH" in \
      amd64) echo x86_64-unknown-linux-gnu > /rust-target ;; \
      arm64) echo aarch64-unknown-linux-gnu > /rust-target ;; \
      *) echo "unsupported arch $TARGETARCH" >&2; exit 1 ;; \
    esac; \
    if [ "$TARGETARCH" = arm64 ] && [ "$(uname -m)" != aarch64 ]; then \
      apt-get update; \
      apt-get install -y --no-install-recommends gcc-aarch64-linux-gnu libc6-dev-arm64-cross; \
      rm -rf /var/lib/apt/lists/*; \
    fi; \
    rustup target add "$(cat /rust-target)"
ENV CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER=aarch64-linux-gnu-gcc
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    set -eux; \
    t="$(cat /rust-target)"; \
    if [ "$t" = aarch64-unknown-linux-gnu ] && [ "$(uname -m)" = aarch64 ]; then \
      unset CARGO_TARGET_AARCH64_UNKNOWN_LINUX_GNU_LINKER; fi; \
    cargo build --release --locked --target "$t" -p valkyr-server --bins; \
    mkdir -p /out/bin /out/state; \
    cp "target/$t/release/valkyr-server" "target/$t/release/valkyr" /out/bin/

# Static busybox, used only by the health check (distroless has no shell).
FROM busybox:1.37-musl AS busybox

FROM gcr.io/distroless/cc-debian12:nonroot
LABEL org.opencontainers.image.title="valkyr-server" \
      org.opencontainers.image.description="Open anti-cheat server: HTTP API, trust ledger, review jury and signed webhooks" \
      org.opencontainers.image.source="https://github.com/kwy404/valkyr" \
      org.opencontainers.image.licenses="MIT OR Apache-2.0"
COPY --from=build /out/bin/ /usr/local/bin/
COPY --from=busybox /bin/busybox /usr/local/bin/busybox
COPY packaging/docker/valkyr.toml /etc/valkyr/valkyr.toml
COPY --from=build --chown=65532:65532 /out/state /var/lib/valkyr
USER 65532:65532
WORKDIR /var/lib/valkyr
VOLUME ["/var/lib/valkyr"]
EXPOSE 7420
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
  CMD ["/usr/local/bin/busybox", "wget", "-q", "-O", "/dev/null", "http://127.0.0.1:7420/v1/health"]
ENTRYPOINT ["/usr/local/bin/valkyr-server"]
CMD ["--config", "/etc/valkyr/valkyr.toml"]
