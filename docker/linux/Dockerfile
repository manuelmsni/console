# Escritorio Debian con XFCE, visible desde el navegador, con Rust y las librerías
# que hacen falta para compilar y probar Console en Linux.
FROM lscr.io/linuxserver/webtop:debian-xfce

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential pkg-config curl ca-certificates git openssh-client \
        libgtk-3-dev libxdo-dev libayatana-appindicator3-dev \
        libx11-dev libxcursor-dev libxrandr-dev libxi-dev \
        libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev \
        libgl1-mesa-dri libegl1 \
        zsh fish \
        gcc-mingw-w64-x86-64 \
    && rm -rf /var/lib/apt/lists/*

# Rust queda en la imagen; lo que se descarga y lo compilado, en /config (un
# volumen), para no repetirlo cada vez que se recrea el contenedor.
ENV RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs \
        | sh -s -- -y --no-modify-path --profile minimal --component clippy \
    && /opt/cargo/bin/rustup target add x86_64-pc-windows-gnu
ENV CARGO_HOME=/config/cargo \
    CARGO_TARGET_DIR=/config/build \
    PATH=/opt/cargo/bin:$PATH

# Las terminales de inicio de sesión rehacen el PATH: se les repite lo anterior.
RUN printf '%s\n' \
        'export RUSTUP_HOME=/opt/rustup' \
        'export CARGO_HOME=/config/cargo' \
        'export CARGO_TARGET_DIR=/config/build' \
        'export PATH=/opt/cargo/bin:$PATH' \
        > /etc/profile.d/rust.sh \
    && echo '. /etc/profile.d/rust.sh' >> /etc/bash.bashrc

# El código viene montado desde el NAS, con otro propietario.
RUN git config --system --add safe.directory /workspace/console
