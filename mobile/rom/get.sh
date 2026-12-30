#!/bin/sh
# Fetches what the system is made of: get.sh arm64|x86_64 DIR [keys]. What it is, is said in base.json.
set -e
H=$(cd "$(dirname "$0")" && pwd); A=$1; D=$2; mkdir -p "$D"; cd "$D"
j() { python3 -c "import json,sys;b=json.load(open('$H/base.json'));print($1)"; }
B=$(j 'b["build"]'); T=$(j "b['$A']['target']"); I=$(j "b['$A']['img']"); U="https://ci.android.com/builds/submitted/$B/$T-userdebug/latest/raw"
f() { [ -s "$1" ] || curl -fsSL --retry 6 --retry-all-errors --retry-delay 5 -A "Mozilla/5.0 (compatible; build-script)" -o "$1" "$U/$1"; }
if [ "$3" = keys ]; then f otatools.zip; mkdir -p tools; unzip -qo otatools.zip "build/make/target/product/security/*" -d tools; rm otatools.zip; exit 0; fi
f "$I" & f otatools.zip & wait
[ -s "$I" ] && [ -s otatools.zip ] || { echo "not all of it came"; exit 1; }
sha256sum "$I" otatools.zip | tee sums.txt
mkdir -p img tools; unzip -qo "$I" -d img; unzip -qo otatools.zip "bin/*" "lib64/*" "build/make/target/product/security/*" "build/make/target/product/gsi/*" -d tools || true; ls tools tools/bin | tr '\n' ' '
