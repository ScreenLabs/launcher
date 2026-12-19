#!/usr/bin/env bash
# Prints the versions the workflows release, one `name=value` per line:
# the mod's and its Minecraft from mod/gradle.properties, the launcher's from
# the workspace. Run from the repository root.
set -euo pipefail

property() {
  grep -E "^$1=" mod/gradle.properties | head -n 1 | cut -d= -f2- | tr -d '[:space:]'
}

mod_version="$(property version)"
minecraft_version="$(property minecraft_version)"
# `cargo pkgid` ends in `#<version>` or `#<name>@<version>`.
launcher_version="$(cargo pkgid -p screen-launcher | sed 's/.*[#@]//')"

for name in mod_version minecraft_version launcher_version; do
  if [ -z "${!name}" ]; then
    echo "não achei $name" >&2
    exit 1
  fi
  echo "$name=${!name}"
done
