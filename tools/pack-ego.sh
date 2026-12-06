#!/usr/bin/env bash
# The package for extensions.gnome.org: everything but the YouTube widget,
# which is only in the copy from GitHub (make pack). Goes to dist/ego/.
#
#   tools/pack-ego.sh [folder]   # also leaves the unpacked copy in folder
set -euo pipefail
root=$(cd "$(dirname "$0")/.." && pwd)
stage=${1:-$(mktemp -d)}
mkdir -p "$stage"
cp -r "$root"/{metadata.json,extension.js,prefs.js,stylesheet.css,lib,icons,assets,editor,apps,schemas} "$stage"/
[[ -f $root/LICENSE ]] && cp "$root"/LICENSE "$stage"/
[[ -f $root/NOTICE ]] && cp "$root"/NOTICE "$stage"/
# The YouTube widget: its window, its sign-in from a browser, and the Shell side.
rm -f "$stage"/apps/youtube.js "$stage"/apps/browserCookies.py "$stage"/lib/widgets/youtube.js
mkdir -p "$root"/dist/ego
extra=()
for d in lib icons assets editor apps; do extra+=(--extra-source="$d"); done
for f in LICENSE NOTICE; do [[ -f $stage/$f ]] && extra+=(--extra-source="$f"); done
gnome-extensions pack --force "${extra[@]}" --out-dir="$root"/dist/ego "$stage"
[[ $# -ge 1 ]] || rm -rf "$stage"
ls "$root"/dist/ego
