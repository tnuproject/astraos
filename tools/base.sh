#!/bin/sh
# The whole system on FreeTNU, for computers that choose it: one file, which
# astra-update lays out beside Debian (crates/init/src/base.rs). Our package has to be
# there already (tools/image.sh). The programs are those of the FreeTNU that
# tools/freetnu.sh names; its packages come from universev2.
#     tools/base.sh            build/base/astraOS-V-freetnu.astraup, and base.size: how much it is laid out
set -eu
cd "$(dirname "$0")/.."; eval "$(sed -n 's/^.*; \(V=[0-9.]* T=[^ ]*\) SUM=.*$/\1/p' tools/freetnu.sh)"; ISO=FreeTNU-$V-x86_64-minimal.iso; d=build/freetnu-$T
# (the sum of the image is in the list that comes with the release)
if [ ! -s "$d/$ISO" ]; then
    mkdir -p "$d"; for f in SHA256SUMS "$ISO"; do curl -fsSL --retry 5 -o "$d/$f.new" "https://github.com/tnuproject/freetnu/releases/download/$T/$f"; mv "$d/$f.new" "$d/$f"; done
    (cd "$d" && grep " $ISO\$" SHA256SUMS | (sha256sum -c - 2>/dev/null || { grep " $ISO\$" SHA256SUMS | shasum -a 256 -c -; })) || { rm -f "$d/$ISO"; echo "FreeTNU is not what it should be"; exit 1; }
fi
g() { git -c advice.detachedHead=false clone -q --depth 1 "$@"; }
[ -d "$d/src" ] || g -b "$T" https://github.com/tnuproject/freetnu "$d/src"
# (the list of its packages, and their keys)
[ -d "$d/src/universev2/dists" ] || { rm -rf "$d/src/universev2"; g --filter=blob:none --sparse https://github.com/tnuproject/universev2 "$d/src/universev2"; git -C "$d/src/universev2" sparse-checkout set dists keys; }
rm -rf build/base; FREETNU="$PWD/$d/src" FREETNU_VERSION=$V FREETNU_ISO="$PWD/$d/$ISO" python3 image/freetnu/build.py build/image/deb build/base; rm -rf build/base/root
