# Compilar y probar en un contenedor

Una imagen con Rust y las librerías necesarias. El contenedor se crea, hace lo pedido y
desaparece; lo descargado y lo compilado se queda en un volumen de Docker.

Desde la raíz del proyecto:

```
docker compose -f docker/build/compose.yaml run --rm build cargo test
docker compose -f docker/build/compose.yaml run --rm build cargo test --features portable
docker compose -f docker/build/compose.yaml run --rm build cargo build
```

Comprobar que Windows sigue compilando (no ejecuta sus tests ni sustituye a probar en Windows):

```
docker compose -f docker/build/compose.yaml run --rm build cargo check --all-targets --target x86_64-pc-windows-gnu
```

Tras cambiar el `Dockerfile`: `docker compose -f docker/build/compose.yaml build`.

Si el código no es del usuario y grupo 1000 (en este caso falla con "could not find Cargo.toml"),
copiar `.env.example` a `.env` y poner los de `stat -c "%u %g" .`

## Ejecutables de Windows para probar

```
docker compose -f docker/build/compose.yaml run --rm build ./scripts/build-windows.sh
```

Deja `console.exe` y `console-portable.exe` en `target/windows/`. Copiarlos al PC antes de
abrirlos. Son de prueba: los oficiales los compila GitHub, que pasa los tests en Windows y los
firma. `cargo-xwin` descarga las librerías de Microsoft (usarlo supone aceptar su licencia).

La normal usa los mismos datos que la Console instalada (`%APPDATA%\console`) y su misma
instancia única: salir antes de la que esté abierta.

## Publicar una versión

Hace falta un token de GitHub limitado a este repositorio (permiso "Contents: read and write")
guardado con el gestor de secretos como `console.github-token`:

```
secret run console.github-token -- ./scripts/release-docker.sh --check    # probar el acceso
secret run console.github-token -- ./scripts/release-docker.sh 1.2.0 "What changed"
```

El nombre y el correo de git tienen que estar en la configuración del propio repositorio
(`git config user.name`, `git config user.email`).

Para probar la ventana a mano está el escritorio de `docker/linux/`.
