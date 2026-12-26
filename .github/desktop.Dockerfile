# Refresh the base and signed Ubuntu snapshot together. Check the image digest with
# docker buildx imagetools inspect buildpack-deps:noble-scm
FROM buildpack-deps:noble-scm@sha256:d7b746095ec84f1113d5015af81d200d0cd383fa70b65417fb088f3e70f68377
RUN set -eu; \
    printf '%s\n' 'Types: deb' \
        'URIs: https://snapshot.ubuntu.com/ubuntu/20261220T000000Z/' \
        'Suites: noble noble-updates noble-security' \
        'Components: main universe' \
        'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg' \
        > /etc/apt/sources.list.d/ubuntu.sources; \
    apt-get -o Acquire::Retries=3 -o APT::Update::Error-Mode=any update; \
    DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
        build-essential pkg-config clang cmake python3 procps zsh libxkbcommon-dev libxkbcommon-x11-dev \
        libwayland-dev libxcb1-dev libxcb-xkb-dev libx11-xcb-dev libvulkan-dev \
        libfontconfig1-dev libfreetype6-dev libssl-dev libzstd-dev; \
    rm -rf /var/lib/apt/lists/*
