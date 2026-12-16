#!/usr/bin/env bash
# Lemnis on the login screen of Arch or CachyOS, beside what is there:
# compiles it, makes a package and gives it to pacman, which asks for the
# password. Again after a change. "sudo pacman -R lemnis" takes it all away.
# The packages stay in target/package, to go back to one:
# sudo pacman -U core/target/package/<the one before>
set -euo pipefail
cd "$(dirname "$0")/session"
out=$(realpath ..)/target/package
mkdir -p "$out"
export LEMNIS_BUILD=$(date +%Y%m%d%H%M%S) PKGDEST=$out BUILDDIR=$out/build PKGEXT=.pkg.tar.zst
# What it needs to run is pacman's to bring, with the package.
makepkg --force --clean --nodeps
package=$(ls -t "$out"/lemnis-*.pkg.tar.zst | head -1)
# The five latest are enough.
ls -t "$out"/lemnis-*.pkg.tar.zst | tail -n +6 | xargs -r rm
echo "$package"
[[ ${1:-} == --only-build ]] || sudo pacman -U --noconfirm "$package"
