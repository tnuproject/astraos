#!/bin/sh
# The kernel of FreeTNU with its drivers into build/freetnu.tar.zst: what the
# package for computers brings beside Linux (image/build.py, crates/init/src/other.rs).
# (made there by tools/parts.py; FREETNU=path/to/parts.tar.zst takes one of your own)
set -e
cd "$(dirname "$0")/.."; V=1.0.0 SUM=47cd19fd730d3d81fefca7c5f3182b0102cf270c5c5ae3701db0cea61f498c15
mkdir -p build; f=build/freetnu.tar.zst
if [ -n "$FREETNU" ]; then cp "$FREETNU" $f; exit; fi
curl -fsSL --retry 5 -o $f.new "https://github.com/tnuproject/freetnu/releases/download/v$V/freetnu-$V-parts.tar.zst"
[ "$( (sha256sum $f.new 2>/dev/null || shasum -a 256 $f.new) | cut -c1-64)" = $SUM ] || { echo "FreeTNU is not what it should be"; exit 1; }
mv $f.new $f
