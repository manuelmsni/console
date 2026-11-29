#!/usr/bin/env bash
# Genera los .exe de Windows desde la imagen de compilación, para probarlos en un PC:
#
#   docker compose -f docker/build/compose.yaml run --rm build ./scripts/build-windows.sh
#
# Quedan en target/windows/. Son de prueba: los oficiales los compila GitHub, que además
# pasa los tests en Windows y los firma. La primera vez cargo-xwin descarga las librerías de
# Microsoft (usarlo supone aceptar su licencia).

set -euo pipefail
cd "$(dirname "$0")/.."

target=x86_64-pc-windows-msvc
output=target/windows
mkdir -p "$output"

build() {
    local file_name=$1
    shift
    # Cada variante en su carpeta de compilación, para no rehacerla al alternar.
    local build_folder=${CARGO_TARGET_DIR:-target}/windows-${file_name%.exe}
    cargo xwin build --release --locked --target "$target" --target-dir "$build_folder" "$@"
    cp "$build_folder/$target/release/console.exe" "$output/$file_name"
}

build console.exe
build console-portable.exe --features portable

echo
ls -l "$output"
