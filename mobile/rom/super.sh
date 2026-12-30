#!/bin/sh
# Puts the system into the pretended phone (Cuttlefish): super.sh BASE OUT. Its own drivers stay as they are.
set -e
B=$(cd "$1" && pwd); O=$(cd "$2" && pwd); T=$B/tools/bin; W=$O/super; mkdir -p "$W"; cd "$W"
"$T/simg2img" "$B/img/super.img" raw.img; "$T/lpunpack" raw.img . ; "$T/lpdump" -j raw.img > lp.json 2>/dev/null || true; S=$(stat -c %s raw.img); rm raw.img; ls -l
set --; G=$((S - 8388608))
for p in system_a vendor_a odm_a vendor_dlkm_a system_dlkm_a odm_dlkm_a; do
  f=$p.img; [ $p = system_a ] && f=$O/system.img; [ -s "$f" ] || continue
  set -- "$@" --partition "$p:readonly:$(stat -c %s "$f"):astra_a" --image "$p=$f"; q=${p%_a}_b; set -- "$@" --partition "$q:readonly:0:astra_b"
done
"$T/lpmake" --metadata-size 65536 --super-name super --metadata-slots 3 --virtual-ab --device "super:$S" --group "astra_a:$G" --group "astra_b:$G" "$@" --sparse --output "$B/img/super.img"
# (what was signed is not what is there any more: say so)
"$T/avbtool" make_vbmeta_image --flags 3 --padding_size 4096 --output "$B/img/vbmeta.img"; rm -r "$W"
