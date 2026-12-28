#!/usr/bin/env bash
# Monta o site publicado: develop como documentação de desenvolvimento e cada
# versão estável (tag vX.Y.Z contida na main) no próprio diretório.
set -euo pipefail

site=$(realpath -m "${1:?uso: assemble-pages.sh DESTINO}")
build=$(realpath "$(dirname "$0")/build-docs.sh")
work=$(mktemp -d)
trap 'git worktree remove --force "$work/tree" 2>/dev/null || true; rm -rf "$work"' EXIT
mkdir -p "$site"

build_ref() {
  local ref=$1 name=$2
  git cat-file -e "$ref:docs/conf.py" 2>/dev/null || return 0
  git worktree add --quiet --detach "$work/tree" "$ref"
  (cd "$work/tree" && "$build" "$site/$name")
  git worktree remove --force "$work/tree"
  printf '<li><a href="%s/">%s</a></li>\n' "$name" "$3" >>"$work/versions"
}

if git show-ref --verify --quiet refs/remotes/origin/main; then
  while read -r tag; do
    [[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || continue
    build_ref "refs/tags/$tag" "$tag" "$tag"
  done < <(git tag --merged refs/remotes/origin/main --sort=-version:refname)
fi
build_ref refs/remotes/origin/develop develop "develop (em desenvolvimento)"

cat >"$site/index.html" <<HTML
<!doctype html>
<html lang="pt-BR">
<meta charset="utf-8">
<meta name="viewport" content="width=device-width">
<title>rats-terminal</title>
<style>
  body { background: #28211c; color: #ebdbb2; font-family: "Monaspice Xe Nerd Font Mono", monospace; margin: 3rem auto; max-width: 40rem; padding: 0 1rem }
  h1 { color: #d79921 }
  a { color: #83a598 }
</style>
<h1>rats-terminal</h1>
<p>Escolha a versão da documentação.</p>
<ul>
$(cat "$work/versions")
</ul>
</html>
HTML
