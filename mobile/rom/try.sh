#!/bin/sh
# Starts the system in a pretended phone and looks at it: try.sh BASE OUT. Needs /dev/kvm and Cuttlefish's host package in BASE/cvd.
B=$(cd "$1" && pwd); O=$(cd "$2" && pwd); H=$(cd "$(dirname "$0")" && pwd); S=$O/shots; mkdir -p "$S"; cd "$B/cvd" || exit 1; export HOME=$PWD
cp -l "$B"/img/* . 2>/dev/null || cp "$B"/img/* .
yes Y | timeout 420 ./bin/launch_cvd --daemon --gpu_mode=guest_swiftshader --cpus 4 --memory_mb 9216 --x_res 720 --y_res 1560 --dpi 300 --refresh_rate_hz 60 --report_anonymous_usage_stats=n --enable_audio=false --enable_sandbox=false > "$O/launch.txt" 2>&1; r=$?; echo "launch: $r"
a() { timeout 40 ./bin/adb -s 0.0.0.0:6520 "$@"; }; ./bin/adb connect 0.0.0.0:6520 >/dev/null 2>&1
L=cuttlefish_runtime
# (it is started when it says so; what it says until then is kept)
n=60; [ $r = 0 ] || n=8; ok=0; for i in $(seq $n); do [ "$(a shell getprop sys.boot_completed 2>/dev/null | tr -d '\r')" = 1 ] && { ok=1; break; }; sleep 4; done; echo "boot_completed: $ok"
a root >/dev/null 2>&1; sleep 3; a logcat -G 16M >/dev/null 2>&1; ./bin/adb connect 0.0.0.0:6520 >/dev/null 2>&1; sleep 1
n() { a exec-out screencap -p > "$S/$1.png" 2>/dev/null; }
a shell setprop log.tag.SysBoard D; a shell getprop > "$O/props.txt"; a shell 'getprop ro.astraos.version; getprop ro.build.display.id; pidof it.astraos.sysboard; dumpsys window | grep -m4 -E "mCurrentFocus|SysBoard"'
if [ $ok = 1 ]; then . "$H/walk.sh"; fi
a logcat -d -b all > "$O/logcat.txt" 2>/dev/null; cp $L/kernel.log $L/launcher.log "$O/" 2>/dev/null; ls -l $L $L/logs 2>/dev/null | grep -i logcat; cp $L/logs/logcat "$O/logcat-all.txt" 2>/dev/null || cp $L/logcat "$O/logcat-all.txt" 2>/dev/null; cp -r $L/instances/cvd-1/logs "$O/" 2>/dev/null
F=$O/logcat-all.txt; [ -s "$F" ] || F=$O/logcat.txt; grep -aE " (SysBoard|AndroidRuntime|DEBUG) *:|FATAL|avc: .*sysboard" "$F" | cut -c1-600 | head -80
./bin/stop_cvd >/dev/null 2>&1; ls -l "$S"; [ $ok = 1 ]
