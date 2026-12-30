#!/bin/sh
# OneOS itself, as its people published it, at the version this was written against: get.sh DIR
set -e
H=$(cd "$(dirname "$0")" && pwd); g() { python3 -c "import json,sys;d=json.load(open('$H/base.json'));print(eval('d'+sys.argv[1]))" "$1"; }
mkdir -p "$1"; cd "$1"; git init -q .; git fetch -q --depth 1 "$(g "['repo']")" "$(g "['commit']")"; git checkout -q FETCH_HEAD; [ "$(git rev-parse HEAD)" = "$(g "['commit']")" ]
[ -f LICENSE ] && [ -f NOTICE ] && [ -f CREDITS.md ]
mkdir -p tools-astra; curl -fsSL --retry 5 -o tools-astra/apktool.jar "$(g "['apktool']['url']")"; S=$(sha256sum tools-astra/apktool.jar | cut -d' ' -f1); [ "$S" = "$(g "['apktool']['sha256']")" ] || { echo "apktool is $S"; exit 1; }
