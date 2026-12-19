#!/usr/bin/env bash
# Decides what a run of release.yml publishes, as `name=value` lines for
# $GITHUB_OUTPUT. Messages for people go to stderr.
#
# Only the commit at the tip of main publishes. A run started by hand on
# another branch, or an old run started again, would otherwise put that
# commit's pack (or launcher) in front of every player.
#
# Needs GITHUB_REF, GITHUB_SHA and an authenticated `gh` (GH_TOKEN, GH_REPO).
# MAIN_SHA overrides asking the remote where main is, for trying this out.
set -euo pipefail

: "${GITHUB_REF:?}" "${GITHUB_SHA:?}"

versions="$(bash .github/scripts/versions.sh)"
eval "$versions"
echo "$versions"

publish=true
if [ "$GITHUB_REF" != "refs/heads/main" ]; then
  echo "::warning title=Nada publicado::Esta execução é de $GITHUB_REF. Só o main publica." >&2
  publish=false
else
  tip="${MAIN_SHA:-$(git ls-remote origin refs/heads/main | cut -f1)}"
  if [ "$tip" != "$GITHUB_SHA" ]; then
    echo "::notice title=Nada publicado::O main já está em ${tip:0:7}; este commit (${GITHUB_SHA:0:7}) ficou para trás e a execução do commit novo cuida de tudo." >&2
    publish=false
  fi
fi

# A release that is there is never made again.
missing() {
  if gh release view "$1" > /dev/null 2>&1; then echo false; else echo true; fi
}

release_mod=false
release_launcher=false
if [ "$publish" = true ]; then
  release_mod="$(missing "mod-$mod_version")"
  release_launcher="$(missing "v$launcher_version")"
fi

echo "publish=$publish"
echo "release_mod=$release_mod"
echo "release_launcher=$release_launcher"
echo "has_msa=${HAS_MSA:-false}"
