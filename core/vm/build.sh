#!/usr/bin/env bash
# The virtual computer and the Lemnis for it, in core/target/vm. Needs podman
# and mkfs.ext4; installs nothing here. "build.sh disk" makes the disk anew.
set -euo pipefail
cd "$(dirname "$0")/.."
out=target/vm
mkdir -p "$out/share" "$out/cargo"
if [[ ${1:-} == disk || ! -f $out/disk.img ]]; then
    podman build -q -t lemnis-vm -f vm/Containerfile vm > /dev/null
    # As root of the container's own users, so that files keep their owners.
    podman unshare bash -euc '
        root=$(podman image mount lemnis-vm)
        cp "$root/boot/lemnis-kernel" "$root/boot/lemnis-initrd" "$1"
        rm -f "$1/disk.img"
        truncate -s 4G "$1/disk.img"
        mkfs.ext4 -q -L lemnis -d "$root" "$1/disk.img"
        podman image unmount lemnis-vm > /dev/null' _ "$out"
fi
podman run --rm --security-opt label=disable -v "$PWD:/src:ro" -v "$PWD/$out/cargo:/cargo" \
    -e CARGO_HOME=/cargo/home -e CARGO_TARGET_DIR=/cargo/target -w /src lemnis-vm \
    cargo build --quiet --locked --release --features lemnis-shell/screen
# Put in place whole: an open virtual computer may be running the old one.
for program in lemnis lemnis-own; do
    cp "$out/cargo/target/release/$program" "$out/share/$program.new"
    mv "$out/share/$program.new" "$out/share/$program"
done
cp own/desktop/* vm/sign.js "$out/share/"
