#!/bin/sh
# What the workflow "oneos" made, opened and signed on the computer of its owner: open.sh oneos-try.zip KEYS OUT.apk
# KEYS holds oneos-try.key (what the file is encrypted for) and oneos-app.jks with oneos-app-pass.key (what the app is
# signed with). The signature has to be the same every time: a phone takes a new version over an old one only then.
set -e
Z=$1; K=$2; O=$3; B=$(ls -d "${ANDROID_HOME:-$HOME/Library/Android/sdk}"/build-tools/37* | tail -1); W=$(python3 -c "import zipfile,sys,json;print(json.loads(zipfile.ZipFile(sys.argv[1]).read('build.json'))['app']['sha256'])" "$Z")
N=$(unzip -Z1 "$Z" | grep '\.cms$'); unzip -p "$Z" "$N" | openssl cms -decrypt -inform DER -binary -inkey "$K/oneos-try.key" -out "$O.part"
S=$(shasum -a 256 "$O.part" | cut -d' ' -f1); [ "$S" = "$W" ] || { echo "it is $S, and should be $W"; exit 1; }
"$B/apksigner" sign --ks "$K/oneos-app.jks" --ks-pass "file:$K/oneos-app-pass.key" --ks-key-alias oneos --v4-signing-enabled false --out "$O" "$O.part"; rm "$O.part"
"$B/apksigner" verify "$O"; shasum -a 256 "$O"; ls -l "$O"
