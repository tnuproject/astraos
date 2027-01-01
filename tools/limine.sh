#!/bin/sh
# The boot loader (Limine, BSD-2-Clause) into build/limine: its files, and the
# tool that makes a disk start on computers from before UEFI.
set -e
cd "$(dirname "$0")/.."; V=v12.13.0 SUM=c0cd09ab58756a1c905ef20343a34cf8d9f94e65d6bc4c6315b4b11f2c705a8b
mkdir -p build/limine; f=build/limine.tar.xz; curl -fsSL --retry 5 -o $f https://github.com/limine-bootloader/limine/releases/download/$V/limine-binary.tar.xz
[ "$( (sha256sum $f 2>/dev/null || shasum -a 256 $f) | cut -c1-64)" = $SUM ] || { echo "Limine is not what it should be"; exit 1; }
tar xf $f -C build/limine --strip-components=1; rm $f; make -s -C build/limine
