#!/usr/bin/env bash
# The headless scenarios against another GNOME, in a container (podman):
#
#   tools/headless/gnome.sh 49|50 [scenario ...] [-- WxH]
#
# The image is built once (lemnis-gnome-49, lemnis-gnome-50). Lemnis is
# mounted read-only and copied in; the results go to .headless/gnome-<version>/.
# GNOME asks logind on the system bus, so that is shared, as it is when the
# scenarios run here.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(realpath "$here/../..")
version=${1:?GNOME version: 49 or 50}
shift
case $version in
    49) fedora=43 ;;
    50) fedora=44 ;;
    *) echo "No image for GNOME $version" >&2; exit 2 ;;
esac
image=lemnis-gnome-$version
podman image exists "$image" ||
    podman build --build-arg FEDORA=$fedora -t "$image" -f "$here/Containerfile" "$here"
results=$root/.headless/gnome-$version
mkdir -p "$results"
podman run --rm --userns=keep-id --security-opt label=disable \
    -v "$root:/src:ro" -v "$results:/results" \
    -v /run/dbus/system_bus_socket:/run/dbus/system_bus_socket \
    ${LEMNIS_PICS:+-v "$LEMNIS_PICS:/pics:ro" -e LEMNIS_PICS=/pics} \
    ${LEMNIS_MANY:+-v "$LEMNIS_MANY:/many:ro" -e LEMNIS_MANY=/many} \
    -e RESULTS=/results "$image" bash -c '
        export XDG_RUNTIME_DIR=/tmp/runtime
        mkdir -m 700 -p "$XDG_RUNTIME_DIR"
        gnome-shell --version
        # A copy of its own: the schemas are compiled in it.
        mkdir /tmp/lemnis
        tar -C /src --exclude=./.git --exclude=./.headless --exclude=./dist \
            --exclude=./.dev -cf - . | tar -C /tmp/lemnis -xf -
        exec /tmp/lemnis/tools/headless/run.sh "$@"' _ "$@"
