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

# Keep the compiler wrapper in the image so frozen builds never fetch tools.
RUN set -eu; \
    case "$(dpkg --print-architecture)" in \
        amd64) arch=x86_64; digest=14a7dbbc66390341a5107c442d01e2c79b384d9730eaa5e480c7fbb75133fecb ;; \
        arm64) arch=aarch64; digest=1fbb6f1e11cd2ffff123b448c45d4b436f79f308a7134a9f1bfb3f1138109007 ;; \
        *) echo "Unsupported sccache architecture" >&2; exit 1 ;; \
    esac; \
    release="sccache-v0.23.0-$arch-unknown-linux-musl"; \
    curl -fsSL --retry 3 --proto '=https' -o /tmp/sccache.tar.gz \
        "https://github.com/mozilla/sccache/releases/download/v0.23.0/$release.tar.gz"; \
    echo "$digest  /tmp/sccache.tar.gz" | sha256sum -c -; \
    tar -xzf /tmp/sccache.tar.gz -C /usr/local/bin --strip-components=1 "$release/sccache"; \
    rm /tmp/sccache.tar.gz; \
    sccache --version
