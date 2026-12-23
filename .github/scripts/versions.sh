#!/usr/bin/env bash
# Prints the version the workflows release, as `launcher_version=<value>`.
# It is the workspace's. Run from the repository root.
set -euo pipefail

# `cargo pkgid` ends in `#<version>` or `#<name>@<version>`.
launcher_version="$(cargo pkgid -p pericles | sed 's/.*[#@]//')"
if [ -z "$launcher_version" ]; then
  echo "não achei launcher_version" >&2
  exit 1
fi
echo "launcher_version=$launcher_version"
