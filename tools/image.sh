#!/bin/sh
# The whole image, on a computer with Linux and Docker (as the runners of GitHub):
# our package, Debian around it, and the USB stick. The programs have to be
# built before (tools/build.sh, tools/miria.sh). tools/image.sh [test]
set -e
cd "$(dirname "$0")/.."; A=${ASTRA_ARCH:-x86_64}; case $A in x86_64) D=amd64 S=;; aarch64) D=arm64 S=-aarch64;; esac
[ -d build/limine ] || sh tools/limine.sh
# (the second kernel, for PCs only)
[ $A != x86_64 ] || [ -f build/freetnu.tar.zst ] || sh tools/freetnu.sh
python3 image/build.py deb; V=$(python3 image/build.py version); o=build/image$S
docker run --rm --privileged -e LEVEL -v "$PWD:/w" debian:trixie sh /w/image/debian/root.sh "/w/$o/astraos_${V}_$D.deb" "/w/$o" "${1:-release}" $(ls build/protontnu/*_$D.deb 2>/dev/null)
[ -z "$(command -v sudo)" ] || sudo chown "$(id -u):$(id -g)" $o/root.sqfs $o/vmlinuz $o/initrd.img $o/packages.list
[ "$1" != test ] || case $A in x86_64) more="console=ttyS0";; *) more="console=ttyAMA0";; esac
python3 image/build.py iso --options "$more"
python3 image/build.py bundle; python3 image/build.py move
