# astraOS inside OneOS. Its system is started there without init, so what mobile/rom/files/system/etc/init/astra.rc says
# is done here: the drivers of this phone (mobile/drivers) are laid at /oem, and over the places that Android reads only in
# the system. Read in by guest_prepare.sh (ASTRA=lay) and by guest_props.sh (ASTRA=props); for other systems it does nothing.
astra_ours() { [ -f "$STAGE/astraos_oem.tar" ] && [ ! -L "$STAGE/astraos_oem.tar" ] && grep -q '^  "image": "astraos' "$STAGE/.oneos_stage" 2>/dev/null; }
# (what Astraify brought for just this phone comes before what was built in; only root can put something there)
astra_tar() {
    AT=/data/adb/astraos/oem.tar
    if [ -f "$AT" ] && [ ! -L "$AT" ] && [ ! -L "${AT%/*}" ] && [ "$(stat -c %u "$AT" 2>/dev/null)" = 0 ] && tar -xOf "$AT" oem.prop 2>/dev/null | grep -q '^ro\.astraos\.device=.'; then echo "$AT"; else echo "$STAGE/astraos_oem.tar"; fi
}
# Another phone than the one whose drivers were built in: it is looked at (probe.sh: its parts, nothing of its owner), and what
# fits is chosen here, by the same program that chooses on a computer (crates/drivers). If that fails, Android's own values stay.
astra_chosen() {
    AD="$STAGE/astraos_drivers"; [ ! -L "$AD" ] && [ -f "$AD.tar" ] && [ ! -L "$AD.tar" ] || return 1; rm -rf "$AD"; mkdir -p "$AD" && $BB tar -xf "$AD.tar" -C "$AD" && chmod 755 "$AD/driver" || return 1
    $BB timeout 40 sh "$AD/probe.sh" </dev/null > "$AD/report.txt" 2>/dev/null; mkdir -p "$STAGE/oem"; "$AD/driver" lay "$AD/drivers" "$AD/report.txt" "$STAGE/oem" && [ -s "$STAGE/oem/oem.prop" ]
}
astra_of() { tar -xOf "$1" oem.prop 2>/dev/null | sed -n 's/^ro.astraos.device=//p' | head -1; }
astra_lay() {
    AT1=$(astra_tar); rm -f "$STAGE/oem/.chosen"
    if [ "$AT1" = "$STAGE/astraos_oem.tar" ] && [ "$(astra_of "$AT1")" != "$(getprop ro.product.device)" ]; then
        astra_chosen || { echo "astraOS: no drivers were chosen for $(getprop ro.product.device)"; mkdir -p "$STAGE/oem"; echo "ro.astraos.device=$(getprop ro.product.device)" > "$STAGE/oem/oem.prop"; }
        touch "$STAGE/oem/.chosen"
    else mkdir -p "$STAGE/oem" && $BB tar -xf "$AT1" -C "$STAGE/oem" || { echo "astraOS: the drivers could not be laid down"; return 1; }; fi
    find "$STAGE/oem" -type d -exec chmod 755 {} + ; find "$STAGE/oem" -type f -exec chmod 644 {} + ; chown -R 0:0 "$STAGE/oem"
    OEM_FILES="$OEM_FILES astraos"; echo "astraOS: drivers of $(sed -n 's/^ro.astraos.device=//p' "$STAGE/oem/oem.prop") laid at /oem"
    # (in memory: the storage of the phone may be of a kind that cannot be a layer)
    AO="$STAGE/astraos_over"; [ ! -L "$AO" ] || return 1; mkdir -p "$AO"
    mount | grep -q " $AO " || $BB mount -t tmpfs -o size=8m,mode=755 tmpfs "$AO" || return 1; $BB mount --make-private "$AO" 2>/dev/null
    for d in overlay etc/displayconfig usr; do
        [ -d "$STAGE/oem/over/product/$d" ] && [ -d "$GUEST_PRODUCT/$d" ] || continue
        rm -rf "$AO/$d"; mkdir -p "$AO/$d" && cp -R "$STAGE/oem/over/product/$d/." "$AO/$d/" && $BB chcon -h -R u:object_r:system_file:s0 "$AO/$d" 2>/dev/null
        if $BB mount -t overlay overlay -o "ro,lowerdir=$AO/$d:$GUEST_PRODUCT/$d" "$GUEST_PRODUCT/$d"; then echo "astraOS: laid over product/$d"
        else for f in "$AO/$d"/*; do [ -f "$f" ] && [ -f "$GUEST_PRODUCT/$d/${f##*/}" ] && $BB mount --bind "$f" "$GUEST_PRODUCT/$d/${f##*/}"; done; echo "astraOS: product/$d: only what is there already"; fi
    done
}
# What astraOS itself says, and what fell over, for whoever looks for a fault with a cable: adb may read it from One UI as well
# (the whole log of OneOS belongs to root). Two files of two megabytes, and nobody but root and adb can open them.
astra_told() {
    AL=/data/local/tmp/astraos_log; [ ! -L "$AL" ] || return 0
    for p in $(pgrep -f "^logcat .*$AL/said" 2>/dev/null) $(pgrep -f "timeout 7200 logca[t] .*$AL/said" 2>/dev/null); do kill "$p" 2>/dev/null; done
    rm -rf "$AL"; mkdir -p "$AL" && chown 0:2000 "$AL" && chmod 2750 "$AL" || return 0
    $BB setsid $BB timeout 7200 logcat -b main,system,crash,events -v time -f "$AL/said.txt" -r 2048 -n 1 -s SysBoard:V Lyra:V myastra:V AndroidRuntime:E DEBUG:F am_kill:I am_anr:I </dev/null >/dev/null 2>&1 &
}
if astra_ours; then case "${ASTRA:-}" in
    lay) astra_told || true; astra_lay || true ;;
    # only what is astraOS's own, one line each; the phone's names stay as they are
    props) { if [ -f "$STAGE/oem/.chosen" ]; then cat "$STAGE/oem/oem.prop"; else tar -xOf "$(astra_tar)" oem.prop; fi; } 2>/dev/null | sed -n '/^ro\.astraos\.[a-z0-9_.]*=[^`$\\]*$/p' ;;
esac; fi
unset ASTRA
