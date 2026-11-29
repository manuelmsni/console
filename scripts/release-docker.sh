#!/usr/bin/env bash
# Publica una versión desde la imagen de compilación (docker/build), con el token de GitHub
# que entrega `secret run`:
#
#   secret run console.github-token -- ./scripts/release-docker.sh 1.2.0 "Lo que ha cambiado"
#   secret run console.github-token -- ./scripts/release-docker.sh --check    # solo probar el acceso
#
# El token pasa al contenedor por la entrada estándar y se queda en memoria (tmpfs): no va en
# variables de entorno ni en argumentos, y desaparece con el contenedor.

set -euo pipefail
cd "$(dirname "$0")/.."

token_file=${CREDENTIALS_DIRECTORY:-}/console.github-token
[[ -r $token_file ]] || {
    echo "Falta el token: ejecutar con 'secret run console.github-token -- $0 ...'" >&2
    exit 1
}

if [[ ${1:-} == --check ]]; then
    command=(env GIT_TERMINAL_PROMPT=0 git push --dry-run origin HEAD)
else
    command=(./scripts/release.sh "$@")
fi

# La umask solo para el fichero del token: lo que cree git debe quedar con los permisos normales.
docker compose -f docker/build/compose.yaml run --rm -T build \
    bash -c '(umask 077; cat > /run/secrets/github-token) && exec "$@"' publish "${command[@]}" < "$token_file"
