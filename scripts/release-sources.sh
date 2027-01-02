#!/bin/bash
# Construire depuis les seuls fichiers de la révision testée, jamais depuis le dossier de travail.
set -euo pipefail
revision="${1:?commit}"
prefix="${2:?nom de version}"
[[ "$prefix" =~ ^HelloPhotons-[0-9A-Za-z.-]+$ ]]
[[ "$(git rev-parse HEAD)" == "$revision" ]]
paths=(.github/workflows app crates scripts tools/hp-mcp tools/genfits docs/fiches docs/ROADMAP.md
       docs/DISTRIBUTION.md website/app-versions.json website/index.html README.md README.fr.md CREDITS.md
       Cargo.toml Cargo.lock LICENSE deny.toml rustfmt.toml .gitattributes)
files="$(git ls-tree -r --name-only "$revision" -- "${paths[@]}")"
if grep -Eq '(^|/)(\.env[^/]*|feedback\.json|CLAUDE\.md|AGENTS\.md|[^/]*local\.json|validation/|node_modules/|target/)' <<< "$files"; then
  echo "Archive interrompue, présence de fichiers réservés au développement." >&2
  exit 1
fi
git archive --format=tar.gz --prefix="$prefix/" -o "release-staging/$prefix-source.tar.gz" "$revision" -- "${paths[@]}" ':(exclude)app/src-tauri/examples/repair_dirty_helene.rs'
