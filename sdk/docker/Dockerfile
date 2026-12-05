# Build environment for sdk/docker-dist: Debian 12 (glibc 2.36), so the toolchain in the
# tarball runs on Linux distributions with glibc 2.36 or newer.
ARG BASE=debian:12@sha256:1d04200c2ece1d4d75a2a6f8e11ebce7d86a2ae28b34bb2c9cbb3ee9f4953e75
FROM ${BASE}

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential ca-certificates cmake curl file git ninja-build pkg-config python3 \
        xz-utils \
    && rm -rf /var/lib/apt/lists/*
