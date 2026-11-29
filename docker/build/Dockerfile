# Lo necesario para compilar Console, pasar sus tests y publicar, sin escritorio.
# La versión de Rust va fijada para que no cambie sola: subirla a propósito.
FROM rust:1.100.0-bookworm

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        pkg-config git openssh-client \
        libgtk-3-dev libxdo-dev libayatana-appindicator3-dev \
        libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
        libxkbcommon-dev libwayland-dev \
        gcc-mingw-w64-x86-64 \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add x86_64-pc-windows-gnu

# Se ejecuta con el usuario dueño del código, no como root: lo que se descarga y
# lo compilado van a /cache (un volumen), donde puede escribir cualquiera.
ENV HOME=/tmp \
    CARGO_HOME=/cache/cargo \
    CARGO_TARGET_DIR=/cache/target
RUN mkdir -p /cache/cargo /cache/target && chmod -R 1777 /cache

# Para publicar: git toma el acceso a GitHub de GITHUB_TOKEN, solo si se le pasa
# al ejecutar. No se guarda en la imagen ni en ningún volumen.
RUN git config --system --add safe.directory /workspace/console \
    && git config --system credential.https://github.com.helper \
        '!f() { test "$1" = get && test -n "$GITHUB_TOKEN" && echo username=x-access-token && echo "password=$GITHUB_TOKEN"; }; f'

WORKDIR /workspace/console
