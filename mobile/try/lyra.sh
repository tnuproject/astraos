#!/bin/sh
# An app written in Lyra, made for phones as Astra Code does it: lyra.sh PLAYER.apk OUT.apkg. With $ANDROID_HOME it is also
# looked at by the tools of Android, who say whether they would take it.
set -e
H="$(cd "$(dirname "$0")/../.." && pwd)"; T=$(mktemp -d); trap 'rm -rf "$T"' EXIT; mkdir -p "$T/a/src"; export ASTRA_PLAYER="$(realpath "$1")" ASTRA_ASSETS="$H/assets" APKG_KEY="$T/maker.key"
sed -e '/^menu "File"/,/^}/d' -e 's/NAME/Da fare/g' "$H/apps/code/templates/list/src/main.lyra" > "$T/a/src/main.lyra"; cat >> "$T/a/src/main.lyra" <<'E'

on start { app.stay() }
window second "Seconda", width: 300, height: 300 { column(gap: 12) { title("Seconda"); text("\(win.width) × \(win.height)") }.padding(20) }
menu "Vai" { command("Seconda") { open("second") } }
E
echo '{ "id": "app.dafare", "name": "Da fare", "version": "1.2.0", "author": "astraOS", "about": "", "icon": "reminders", "category": "productivity", "device": "phone", "stays": true, "allow": ["network"] }' > "$T/a/app.json"
cd "$H"; cargo run -q -p lyra --bin apkg -- pack "$T/a" -o "$2"; cargo run -q -p lyra --bin apkg -- info "$2" | tail -5; ls -l "$2"
B=$(ls -d "$ANDROID_HOME"/build-tools/* 2>/dev/null | sort -V | tail -1); [ -n "$B" ] || exit 0
cargo run -q -p lyra --bin apkg -- unpack "$2" "$T/u"; cp "$T/u/app.apk" "${2%.apkg}.apk"; "$B/apksigner" verify --verbose "$T/u/app.apk" | head -3; "$B/zipalign" -c -P 16 -v 4 "$T/u/app.apk" | tail -1; "$B/aapt2" dump badging "$T/u/app.apk" | grep -E "^package|^application|uses-permission|launchable"
