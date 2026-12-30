#!/bin/sh
# sounds.sh OUT : what a phone sounds like (sounds.rs), as the files that Android takes: OUT/{ringtones,notifications,alarms,ui}/NAME.ogg
set -e; o=$1; here=$(cd "$(dirname "$0")" && pwd); w=$(mktemp -d)
rustc -O --edition 2021 -o "$w/sounds" "$here/sounds.rs"; "$w/sounds" "$w/wav"
for d in ringtones notifications alarms ui; do mkdir -p "$o/$d"; for f in "$w/wav/$d"/*.wav; do n=$(basename "$f" .wav)
  # (a tone that rings again and again says so itself)
  if command -v oggenc >/dev/null; then set --; [ $d = ringtones ] || [ $d = alarms ] && set -- -c ANDROID_LOOP=true; oggenc -Q -q 5 -t "$n" "$@" -o "$o/$d/$n.ogg" "$f"
  else ffmpeg -v error -y -i "$f" -strict -2 -c:a vorbis -b:a 128k -metadata title="$n" "$o/$d/$n.ogg"; fi; done; done
rm -r "$w"
