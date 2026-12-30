#!/system/bin/sh
# What a phone is made of, for `driver`: one thing a line. Nothing of its owner: no numbers, no names, no apps.
p() { v=$(getprop "$2"); [ -n "$v" ] && printf '%s\t%s\n' "$1" "$v"; }
o() { while read -r x; do [ -n "$x" ] && printf '%s\t%s\n' "$1" "$x"; done; }
p device ro.product.device; p device ro.product.vendor.device; p model ro.product.model; p soc ro.soc.model; p platform ro.board.platform; p maker ro.product.manufacturer; p sdk ro.build.version.sdk; p vndk ro.vndk.version; p api ro.vendor.api_level; p ui ro.build.version.oneui; p kernel ro.kernel.version
uname -r | o kernel; dumpsys SurfaceFlinger 2>/dev/null | sed -n 's/^GLES: [^,]*, *\([^,]*\),.*/\1/p' | sed 's/(TM)//g;s/  */ /g' | o gpu
for k in persist.radio.multisim.config ro.hardware.egl ro.hardware.vulkan ro.boot.nfc.feature.chipname ro.hardware.nfc_nci ro.treble.enabled ro.boot.dynamic_partitions; do v=$(getprop $k); [ -n "$v" ] && printf 'prop\t%s=%s\n' "$k" "$v"; done
{ service list | sed -n 's/^[0-9]*[[:space:]]*\([a-zA-Z0-9_.]*\/[a-zA-Z0-9_.]*\):.*/\1/p'; lshal -i --neat 2>/dev/null | sed 's/[[:space:]].*//'; } | grep -E '^(android\.hardware|vendor\.|com\.)' | sort -u | o hal
for n in /dev/kgsl-3d0 /dev/mali0 /dev/dri/card0 /dev/snd/controlC0 /dev/qbt2000_fd /dev/esfp0 /dev/goodix_fp /dev/video0 /dev/media0 /dev/pn547 /dev/sec-nfc /dev/st21nfc /dev/mst_ctrl /dev/ttyHS0; do [ -e $n ] && echo $n; done | o node
for f in /sys/class/sensors /sys/class/power_supply/battery/capacity /vendor/lib64/egl/libGLES_adreno.so /vendor/lib64/egl/libGLESv2_adreno.so /vendor/lib64/egl/libGLES_mali.so; do [ -e $f ] && echo $f; done | o file
{ sed 's/ .*//' /proc/modules; for d in /sys/bus/platform/drivers /sys/bus/i2c/drivers /sys/bus/spi/drivers; do ls $d; done; sed -n 's/.*\]: *[^ ]* - *\(.*\)/\1/p' /proc/asound/cards; sed -n 's/^N: Name="\(.*\)"/\1/p' /proc/bus/input/devices; ls /sys/class/power_supply /sys/class/nfc_sec /sys/class/drm; } 2>/dev/null | sort -u | o driver
{ sed -n 's/^N: Name="\(.*\)"/\1/p' /proc/bus/input/devices; getevent -pl 2>/dev/null | sed -n 's/.*name: *"\(.*\)"/\1/p'; } 2>/dev/null | sort -u | o input
ls /sys/class/net 2>/dev/null | o net
