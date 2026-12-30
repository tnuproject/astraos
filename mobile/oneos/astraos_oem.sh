# astraOS inside OneOS. Its system is started there without init, so what mobile/rom/files/system/etc/init/astra.rc says
# is done here: the drivers of this phone (mobile/drivers) are laid at /oem, and over the places that Android reads only in
# the system. Read in by guest_prepare.sh (ASTRA=lay) and by guest_props.sh (ASTRA=props); for other systems it does nothing.
astra_ours() { [ -f "$STAGE/astraos_oem.tar" ] && [ ! -L "$STAGE/astraos_oem.tar" ] && grep -q '^  "image": "astraos' "$STAGE/.oneos_stage" 2>/dev/null; }
# (what Astraify brought for just this phone comes before what was built in; only root can put something there)
astra_tar() {
    AT=/data/adb/astraos/oem.tar
    if [ -f "$AT" ] && [ ! -L "$AT" ] && [ ! -L "${AT%/*}" ] && [ "$(stat -c %u "$AT" 2>/dev/null)" = 0 ] && tar -xOf "$AT" oem.prop 2>/dev/null | grep -q '^ro\.astraos\.device=.'; then echo "$AT"; else echo "$STAGE/astraos_oem.tar"; fi
}
astra_lay() {
    mkdir -p "$STAGE/oem" && $BB tar -xf "$(astra_tar)" -C "$STAGE/oem" || { echo "astraOS: the drivers could not be laid down"; return 1; }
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
if astra_ours; then case "${ASTRA:-}" in
    lay) astra_lay || true ;;
    # only what is astraOS's own, one line each; the phone's names stay as they are
    props) tar -xOf "$(astra_tar)" oem.prop 2>/dev/null | sed -n '/^ro\.astraos\.[a-z0-9_.]*=[^`$\\]*$/p' ;;
esac; fi
unset ASTRA
