# Build environment for sdk/docker-dist: Debian 12 (glibc 2.36), so the toolchain in the
# tarball runs on Linux distributions with glibc 2.36 or newer.
ARG BASE=debian:12@sha256:1d04200c2ece1d4d75a2a6f8e11ebce7d86a2ae28b34bb2c9cbb3ee9f4953e75
FROM ${BASE}

RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential ca-certificates cmake curl file git ninja-build pkg-config python3 \
        xz-utils \
    && rm -rf /var/lib/apt/lists/*

# AgonDev, assembled in /opt/agondev: libagon.a and linker.conf from an AgonDev release, and
# GNU Binutils for z80-none-elf built here, named ez80-none-elf-* as in AgonDev (the
# release's own binutils need glibc 2.38).
ARG AGONDEV=v0.21
ARG AGONDEV_SHA256=9996317f9ffe5c418888e632c500044bce5264a5763fc5844dbae9438fdd8818
RUN mkdir /tmp/ad && cd /tmp/ad \
    && curl -fsSLO "https://github.com/AgonPlatform/agondev/releases/download/${AGONDEV}/agondev-linux_x86_64.tar.gz" \
    && echo "${AGONDEV_SHA256}  agondev-linux_x86_64.tar.gz" | sha256sum -c - \
    && tar -xzf agondev-linux_x86_64.tar.gz ./agondev/lib/libagon.a ./agondev/config/linker.conf \
    && mkdir -p /opt/agondev/lib /opt/agondev/config \
    && cp agondev/lib/libagon.a /opt/agondev/lib/ \
    && cp agondev/config/linker.conf /opt/agondev/config/ \
    && cd / && rm -rf /tmp/ad

ARG BINUTILS=2.45
ARG BINUTILS_SHA256=c50c0e7f9cb188980e2cc97e4537626b1672441815587f1eab69d2a1bfbef5d2
RUN mkdir /tmp/bu && cd /tmp/bu \
    && curl -fsSLO "https://ftp.gnu.org/gnu/binutils/binutils-${BINUTILS}.tar.xz" \
    && echo "${BINUTILS_SHA256}  binutils-${BINUTILS}.tar.xz" | sha256sum -c - \
    && tar -xJf "binutils-${BINUTILS}.tar.xz" \
    && mkdir build && cd build \
    && "../binutils-${BINUTILS}/configure" --prefix=/opt/agondev --target=z80-none-elf \
        --program-prefix=ez80-none-elf- --disable-nls --disable-werror --disable-gdb \
        --disable-gdbserver --disable-sim --disable-gprofng MAKEINFO=true \
    && make -j"$(nproc)" MAKEINFO=true && make install-strip MAKEINFO=true \
    && cd / && rm -rf /tmp/bu
ENV AGONDEV=/opt/agondev
