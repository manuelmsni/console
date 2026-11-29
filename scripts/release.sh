#!/usr/bin/env bash
# Publica una versión nueva de Console desde Linux (lo mismo que release.ps1).
#
#   ./scripts/release.sh 1.2.0 "Ctrl + clic abre los enlaces"
#
# 1. Comprueba que no hay cambios sin confirmar y que la versión es la de Cargo.toml (si aún
#    no se ha publicado) o una mayor.
# 2. Pasa los tests de la versión normal y de la portable.
# 3. Pone la versión en Cargo.toml, crea el commit y la etiqueta vX.Y.Z (con las novedades
#    como mensaje) y lo sube a GitHub.
# 4. Al llegar la etiqueta, GitHub Actions (.github/workflows/release.yml) compila todos los
#    tipos de programa y publica la release.
#
# Aquí los tests son los de Linux. Los de Windows los pasa GitHub antes de compilar: si fallan,
# la etiqueta queda subida pero no se publica la release.
#
# No guarda ninguna credencial: la subida usa tu acceso normal a git.

set -euo pipefail
cd "$(dirname "$0")/.."

stop_release() {
    echo "No se publica: $1" >&2
    exit 1
}

checked() {
    local description=$1
    shift
    echo "==> $description"
    "$@" || stop_release "falló: $description"
}

# --- Comprobaciones -----------------------------------------------------------
version=${1:-}
notes=${2:-}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || stop_release "uso: $0 X.Y.Z [novedades] (por ejemplo 1.2.0)"
tag="v$version"

command -v cargo > /dev/null || stop_release "no se encuentra cargo"
git rev-parse --is-inside-work-tree > /dev/null 2>&1 || stop_release "esta carpeta no es un repositorio git"
origin=$(git remote get-url origin 2> /dev/null) ||
    stop_release "no hay remoto 'origin' (git remote add origin https://github.com/<usuario>/<repo>.git)"
[[ -n $(git config user.name) && -n $(git config user.email) ]] ||
    stop_release "falta el nombre o el correo de git (git config user.name, git config user.email)"
[[ -z $(git status --porcelain) ]] || stop_release "hay cambios sin confirmar; haz commit o descártalos antes"
[[ -z $(git tag --list "$tag") ]] || stop_release "la etiqueta $tag ya existe"
# Antes de crear nada: sin acceso, el commit y la etiqueta se quedarían a medias.
checked "Acceso para subir a GitHub" env GIT_TERMINAL_PROMPT=0 git push --dry-run --quiet origin HEAD

current=$(sed -nE 's/^version *= *"([0-9]+\.[0-9]+\.[0-9]+)".*/\1/p' Cargo.toml | head -n 1)
# Se puede publicar la versión que ya tiene Cargo.toml (por ejemplo, la primera) o una mayor.
lowest=$(printf '%s\n%s\n' "$current" "$version" | sort -V | head -n 1)
[[ $version == "$current" || $lowest == "$current" ]] ||
    stop_release "$version es menor que la versión actual ($current)"

if [[ -z $notes && -t 0 ]]; then
    read -r -p "Novedades de la $tag (una línea; Enter para dejarlo vacío): " notes
fi
notes=${notes:-"Versión $version"}

# --- Tests ----------------------------------------------------------------------
checked "Tests (versión normal)" cargo test --quiet
checked "Tests (versión portable)" cargo test --quiet --features portable

# --- Versión, commit, etiqueta y subida -----------------------------------------
if [[ $version != "$current" ]]; then
    echo "==> Versión $current -> $version"
    sed -i -E "0,/^version *= *\"[^\"]*\"/s//version = \"$version\"/" Cargo.toml
    checked "Actualizar Cargo.lock" cargo check --quiet
    checked "Añadir al commit" git add Cargo.toml Cargo.lock
    checked "Commit" git commit -m "Versión $version"
else
    echo "==> Se publica la versión que ya tiene Cargo.toml ($version)"
fi
checked "Etiqueta $tag" git tag -a "$tag" -m "$notes"
checked "Subir la rama" git push origin HEAD
checked "Subir la etiqueta" git push origin "$tag"

repository=$(sed -E 's#^.*github\.com[:/]##; s#\.git$##' <<< "$origin")
echo
echo "Hecho. GitHub está compilando y publicando la $tag:"
echo "  https://github.com/$repository/actions"
echo "  https://github.com/$repository/releases/tag/$tag"
