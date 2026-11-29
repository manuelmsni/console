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

## Publicar una versión

Con un token de GitHub limitado a este repositorio (permiso "Contents: read and write") en la
variable `GITHUB_TOKEN` de la terminal:

```
docker compose -f docker/build/compose.yaml run --rm build ./scripts/release.sh 1.2.0 "What changed"
```

El token no se guarda. El nombre y el correo de git tienen que estar en la configuración del
propio repositorio (`git config user.name`, `git config user.email`).

Para probar la ventana a mano está el escritorio de `docker/linux/`.
