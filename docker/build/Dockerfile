# Lo necesario para compilar Console, pasar sus tests y publicar, sin escritorio.
# La versión de Rust va fijada para que no cambie sola: subirla a propósito.
FROM rust:1.100.0-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        pkg-config git openssh-client \
        libdbus-1-dev libgtk-3-dev libxdo-dev libayatana-appindicator3-dev \
        libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
        libxkbcommon-dev libwayland-dev \
        gcc-mingw-w64-x86-64 \
        clang lld llvm \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-gnu x86_64-pc-windows-msvc \
    # Para generar los .exe de Windows igual que con el compilador de Microsoft.
    && cargo install cargo-xwin --version 0.24.2 --locked \
    && rm -rf /usr/local/cargo/registry

# Se ejecuta con el usuario dueño del código, no como root: lo que se descarga y
# lo compilado van a /cache (un volumen), donde puede escribir cualquiera.
ENV HOME=/tmp \
    CARGO_HOME=/cache/cargo \
    CARGO_TARGET_DIR=/cache/target \
    XWIN_CACHE_DIR=/cache/xwin
RUN mkdir -p /cache/cargo /cache/target /cache/xwin && chmod -R 1777 /cache

# Para publicar: git toma el acceso a GitHub del fichero que deja
# scripts/release-docker.sh en memoria. No se guarda en la imagen ni en ningún volumen.
RUN git config --system --add safe.directory /workspace/console \
    && git config --system credential.https://github.com.helper \
        '!f() { test "$1" = get && test -r /run/secrets/github-token && echo username=x-access-token && echo "password=$(cat /run/secrets/github-token)"; }; f'

WORKDIR /workspace/console
