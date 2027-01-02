# What is looked at (read by try.sh): a, n and S are there. The screen has 720 x 1560 dots, 1.875 for a point:
# fewer than a phone has, because the processor draws them all here.
p() { awk "BEGIN{printf \"%d\", $1*1.875}"; }
tap() { a shell input tap $(p $1) $(p $2); sleep "${3:-1}"; }
drag() { a shell input swipe $(p $1) $(p $2) $(p $3) $(p $4) "$5"; sleep "${6:-1.2}"; }
# (where the keys of the lock begin: higher as soon as there is a sign for the finger below them)
PAD=317
digits() { for d in $(echo "$1" | sed 's/./& /g'); do case $d in 0) x=192; y=$(($2 + 273));; *) x=$((92 + (d - 1) % 3 * 100)); y=$(($2 + (d - 1) / 3 * 91));; esac; tap $x $y 0.7; done; }
# opened with the code: dark and lit once more if a touch got lost, for a pretended phone may stand still for seconds
where() { a shell uiautomator dump /data/local/tmp/u.xml >/dev/null; a shell cat /data/local/tmp/u.xml | python3 -c 'import re,sys; b=[re.search(r"bounds=\"\[(\d+),(\d+)\]\[(\d+),(\d+)\]", x) for x in re.findall(r"<node[^>]*EditText[^>]*", sys.stdin.read())]; print(*(lambda m: (int(m[3])+73, int(m[4])-36))(b[-1]) if b and b[-1] else (0,0))' > "$O/at.txt"; }
unlock() { for i in 1 2 3 4 5 6; do a shell dumpsys trust | grep -q "deviceLocked=0" && return; [ "$i" = 1 ] || { echo "walk: still locked ($i)"; a shell input keyevent 223; sleep 3; a shell input keyevent 224; sleep "$((i * 2))"; drag 192 826 192 400 200 2; drag 192 700 192 200 180 "$i"; }; digits 280419 $PAD; sleep "$((2 + i))"; done; echo "walk: Android keeps the phone locked"; }
# back until Android's picker is gone; and the power button as a finger holds it, which "input" does not do
back() { for i in 1 2 3 4 5; do a shell input keyevent 4; sleep 3; a shell dumpsys activity activities | grep -m1 ResumedActivity | grep -q documentsui || return; done; echo "walk: the picker stays"; }
power() { d=$(a shell getevent -pl | tr -d '\r' | awk '/^add device/{d=$4} /KEY_POWER/{print d; exit}'); [ -n "$d" ] || { echo "walk: no power button"; return; }; a shell "sendevent $d 1 116 1; sendevent $d 0 0 0; sleep $1; sendevent $d 1 116 0; sendevent $d 0 0 0"; }
# both at once, for so long
both() { d=$(a shell getevent -pl | tr -d '\r' | awk '/^add device/{d=$4} /KEY_POWER/{print d; exit}'); e=$(a shell getevent -pl | tr -d '\r' | awk '/^add device/{d=$4} /KEY_VOLUMEDOWN/{print d; exit}'); a shell "sendevent $e 1 114 1; sendevent $e 0 0 0; sendevent $d 1 116 1; sendevent $d 0 0 0; sleep $1; sendevent $d 1 116 0; sendevent $d 0 0 0; sendevent $e 1 114 0; sendevent $e 0 0 0"; }
# a finger on the sensor beneath the glass: a real touch at its place, the sensor alone is pretended. And whether something opened the phone
finger() { for i in $(seq "${1:-1}"); do a shell input swipe 360 1163 363 1163 "${2:-700}"; sleep 1; done; }
known() { a shell setprop vendor.fingerprint.virtual.enrollment_hit "$1"; a shell setprop vendor.face.virtual.enrollment_hit "$2"; }
# (dark and lit again, Android has to be locked as well: else it looks for no finger and no face)
shut() { a shell dumpsys trust | grep -q "deviceLocked=1" || echo "walk: Android is open below our lock ($1)"; }
opens() { for i in 1 2 3 4 5 6; do sleep 1; a shell dumpsys trust | grep -q "deviceLocked=0" && { echo "$1 opens the phone:$(a shell dumpsys activity activities | grep -m1 -o "KeyguardShowing=[a-z]*")"; return; }; done; echo "walk: $1 does not open the phone"; }
# everything above the kernel starts again, as it does when a phone changes over from One UI; or the whole phone ("reboot")
again() { was=$(a shell pidof it.astraos.sysboard | tr -d '\r'); a shell setprop sys.boot_completed 0
  if [ "$1" = reboot ]; then a reboot; sleep 20; else a shell "stop; sleep 2; start"; sleep 8; fi
  for i in $(seq 60); do ./bin/adb connect 0.0.0.0:6520 >/dev/null 2>&1; [ "$(a shell getprop sys.boot_completed 2>/dev/null </dev/null | tr -d '\r')" = 1 ] && break; sleep 3; done
  [ "$1" != reboot ] || { a root >/dev/null 2>&1; sleep 3; ./bin/adb connect 0.0.0.0:6520 >/dev/null 2>&1; a shell setprop log.tag.SysBoard DEBUG; }
  for i in $(seq 40); do is=$(a shell pidof it.astraos.sysboard </dev/null | tr -d '\r'); [ -n "$is" ] && [ "$is" != "$was" ] && break; sleep 2; done; sleep 12; }
# then Android wants the code before anything else, and only the lock says that it was there: one try has to be enough
first() { a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 3; echo "$1: $(a shell dumpsys trust | grep -m1 -o "strongAuthRequired=[x0-9a-f]*")"; shut "$1"; n "02g-$1"; drag 192 700 192 200 180 2; n "02h-$1"; digits 280419 317
  for i in 1 2 3 4 5 6 7 8; do sleep 1; a shell dumpsys trust | grep -q "deviceLocked=0" && { echo "$1: the code opens the phone"; n "02i-$1"; return; }; done; echo "walk: THE CODE DOES NOT OPEN THE PHONE ($1)"; n "02i-$1"; a shell dumpsys trust | head -14; a logcat -d -s SysBoard | tail -12; }
next() { tap 192 771 0.2; }; skip() { tap 325 75 0.2; }
# on with it if that was learnt (the button is only there then), else without it: what comes after is still to be seen
learnt() { if a logcat -d -s SysBoard | grep -a "sensors:" | tail -1 | grep -q "$2 learnt true"; then [ "$1" != "the finger" ] || PAD=251; next; else echo "walk: $1 was not learnt"; skip; fi; }
# until the page of that name is there and stands still: a phone that is only pretended is slow, and never as slow as the last time
page() { for i in $(seq 60); do [ "$(a logcat -d -s SysBoard:D | tr -d '\r' | sed -n 's/.*: page //p' | tail -1)" = "$1" ] && { sleep 3; return; }; sleep 0.5; done; echo "walk: no page $1"; }
keys() { for i in $(seq 40); do a shell dumpsys input_method | grep -q 'mInputShown=true' && { sleep 2; return; }; sleep 0.5; done; echo "walk: no keyboard"; }
# the keyboard goes: once more only if it is still there, for without one the same button leads a page back
hide() { for i in 1 2 3; do a shell dumpsys input_method | grep -q "mInputShown=true" || return; a shell input keyevent 4; sleep 3; done; }
# an account that only this phone and the pretended server know (its key: 32 times 7)
KEY=BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc
mine() { a shell 'd=/data/user_de/0/it.astraos.sysboard/files/me; mkdir -p $d; echo "{\"base\":\"http://localhost:8791\",\"token\":\"t\",\"id\":\"anna\",\"name\":\"Anna\",\"mail\":\"anna@example.com\",\"device\":\"d\",\"key\":\"'"$KEY"'\"}" > $d/astraid.json; f=$(dirname $d); chown -R $(stat -c %u:%g $f) $d; chcon -R "$(ls -Zd $f | cut -d" " -f1)" $d; kill $(pidof it.astraos.sysboard)'; }
a shell settings put secure show_ime_with_hard_keyboard 1; a shell setprop log.tag.SysBoard DEBUG
# the first meeting, page after page: the button is always at the same place
sleep 14; a shell input keyevent 224; sleep 4; n 00-hello; next; page Lang; n 00a-lang; next; page Region; n 00b-region; next; page Zone; n 00c-zone; next; page Sim; n 00d-sim; next; page Wifi; sleep 6; n 00e-wifi; tap 192 328 9; n 00e-joined; next; page Id; n 00f-id
tap 192 338; keys; n 00g-keys; a shell input text anna; sleep 2; n 00g-typed; hide; page Id; skip
page Code; n 00h-code; digits 280419 434; sleep 3; n 00i-again; a shell setprop vendor.fingerprint.virtual.next_enrollment 1:200,200,200:true; digits 280419 434; page Finger; n 00j-finger; finger 4; n 00j-finger-learnt; a logcat -d -s SysBoard | grep -a "finger" | tail -3; learnt "the finger" "finger true at [^]]*]"; a shell setprop vendor.face.virtual.next_enrollment 1:500,500,500:true; page Face; n 00j-face; next; sleep 9; n 00j-face-learnt; learnt "the face" "face true"; page Place; n 00k-place; next; page Terms; n 00l-terms; next; page Moves; n 00m-moves; next; page Done; n 00n-done; next; sleep 6; n 01-first
# dark and lit again: now the code is asked for
a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 2; n 02-lock; shut "code"; drag 192 700 192 200 180 2; n 02a-pad; digits 111111 $PAD; n 02b-wrong; sleep 1; unlock
# the finger, and then the face, open it too
known 1 0; a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 3; n 02c-ring; shut "finger"; finger; opens "the finger"; n 02d-finger; unlock
known 0 1; a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 1; n 02e-face; opens "the face"; n 02f-face; known 0 0; unlock; n 03-home; a shell dumpsys trust | head -12
again; first restarted
# (Android has to know it too, else it stops every app that is opened)
a shell dumpsys activity activities | grep -m1 ResumedActivity
a shell cmd overlay lookup android android:dimen/system_gestures_distance_threshold; drag 300 10 300 600 250; n 04-control; drag 50 260 50 260 900; sleep 1; n 04b-tile; tap 192 770 1; drag 262 400 262 400 900; sleep 1; n 04c-light; tap 20 770 1; drag 192 820 192 400 150; drag 80 10 80 600 250; n 05-notes; drag 192 820 192 400 150
drag 192 300 192 650 200; n 06-search; a shell input text set; sleep 2; n 07-found; a shell input keyevent 4; sleep 2; a shell input keyevent 4; sleep 2
drag 330 400 40 400 120; n 08-page2; drag 330 400 40 400 120; n 09-gallery; drag 40 400 330 400 120; drag 40 400 330 400 120; drag 40 400 330 400 120; n 10-left; drag 330 400 40 400 120
# an icon that is held: its menu, and a word that opens the app with
drag 161 296 161 296 900; sleep 1; n 10b-quick; tap 190 387 7; n 10c-camera; a shell dumpsys activity activities | grep -m1 ResumedActivity | grep -q "astraos.camera" || echo "walk: the menu of an icon did not open the camera"; a shell input keyevent 3; sleep 2; drag 326 495 326 495 900; sleep 1; n 10d-quick; tap 20 640 1; n 10e-away
a shell am start -a android.settings.SETTINGS >/dev/null; sleep 14; n 11-settings; a shell dumpsys activity activities | grep -m1 ResumedActivity; drag 192 826 192 500 700; n 12-switcher; a shell input keyevent 3; sleep 2; n 13-home
# one app goes home while the next one is opened already, twice: the last one is there, and nobody waited for those before it
a shell "input tap $(p 148) $(p 396); sleep 0.5; input swipe $(p 192) $(p 826) $(p 192) $(p 560) 80; input tap $(p 234) $(p 396); sleep 0.3; input swipe $(p 192) $(p 826) $(p 192) $(p 560) 80; input tap $(p 234) $(p 495)"; sleep 8; n 13b-together
a shell dumpsys activity activities | grep -m1 ResumedActivity | grep -q "astraos.calculator" || echo "walk: of three apps in a row the last one is not in front"; a logcat -d -s SysBoard | grep -a "did not come" | tail -3 | sed 's/^/walk: /'; a shell input keyevent 3; sleep 3
# power and the lower volume button at once: that is a picture of the screen, and it lies among the photos a moment later
a logcat -c; a shell input keycombination -t 500 25 26; sleep 2; n 13c-shot; sleep 5; { a shell ls -l /sdcard/Pictures/Screenshots; a logcat -d | grep -iE "screenshot|SysBoard: (screen|picture)|KeyGesture|screencap|GlobalScreenshot" | cut -c1-220 | tail -30; } | tr -d '\r' | tee "$O/shot.txt"; grep -q "\.png" "$O/shot.txt" || echo "walk: NO PICTURE OF THE SCREEN"
# WALK=short: does it start, can one get in, and does every app of the system open? The rest only when the whole way is asked for
# what the clients lean on: a film made of pieces, and the quiet page of a site (mobile/try/table)
table() { [ -f "$B/clients/table.apk" ] || return 0; a install -r -g "$B/clients/table.apk" >/dev/null 2>&1 || echo "walk: the table is not installed"; a shell rm -rf /sdcard/Download/Table; a shell am start -W -n app.table/it.astraos.player.Main >/dev/null </dev/null
    for k in $(seq 30); do sleep 5; a shell cat /sdcard/Download/Table/said.txt 2>/dev/null </dev/null | tr -d '\r' > "$O/table.txt"; [ -s "$O/table.txt" ] && break; done; n 65-table; cut -c1-300 "$O/table.txt"; grep -q "page answers" "$O/table.txt" && grep -q "film plays" "$O/table.txt" && grep -q "voice is" "$O/table.txt" || { echo "walk: THE TABLE IS NOT WHOLE"; a logcat -d | grep -aiE "lyra|transformer|ExportException|chromium" | tail -30 | cut -c1-250; }; a shell am force-stop app.table; a uninstall app.table >/dev/null 2>&1; rm "$B/clients/table.apk"; }
# from here on it reaches the net: until now nothing it did went further than this computer (Docker lets nothing through by itself)
net() { sudo -n iptables -P FORWARD ACCEPT && sudo -n sysctl -qw net.ipv4.ip_forward=1; sleep 12; a shell 'echo | nc -w 4 1.1.1.1 443 && echo "walk: the net is there"' || { sudo -n iptables -S FORWARD | head -5; ip -br a | head -12; a shell ip route; }; }
if [ "$WALK" = short ]; then
    net; table
    a shell pm list packages it.astraos | tr -d '\r' | sed 's/package://' | sort > "$O/apps.txt"; for p in $(grep -v "sysboard\|look\|asks\|choose" "$O/apps.txt"); do a shell am start -W -n "$p/it.astraos.player.Main" 2>/dev/null </dev/null | grep -q "Status: ok" || { echo "walk: $p has no face"; continue; }; sleep 3; n "66-${p##*.}"; done; a shell input keyevent 3; sleep 2; n 68-home
    # back from the side of an app, first not far enough: Notes has nothing to go back to, so it leaves the second time
    a shell am start -W -n it.astraos.notes/it.astraos.player.Main >/dev/null </dev/null; sleep 4; front() { a shell dumpsys activity activities | grep -m1 ResumedActivity | tr -d '\r'; }; { a logcat -d -s SysBoard | grep -i "sides"; drag 3 400 34 402 300; front; drag 3 400 240 404 300; sleep 3; front; } | tee "$O/sides.txt"; n 68-side
    # and in an app with pages of its own the page goes with the finger: the edge is the app's then
    a shell am start -W -n it.astraos.files/it.astraos.player.Main >/dev/null </dev/null; sleep 4; tap 156 255 3; n 68a-page; { a shell dumpsys window displays | grep -i "exclusion" | tr -d '\r' | head -4; for m in "DOWN 6 800" "MOVE 40 802" "MOVE 120 802" "MOVE 260 802" "MOVE 380 802"; do a shell input motionevent $m </dev/null; done; n 68b-pulled; a shell input motionevent MOVE 600 802; a shell input motionevent UP 640 802; sleep 2; front; } | tee -a "$O/sides.txt"; n 68c-back
    # the notices, pulled over an app and held half way: the time of the bar is on its way to the middle, and there is no second one
    a shell am start -W -n it.astraos.notes/it.astraos.player.Main >/dev/null </dev/null; sleep 4; a shell "input motionevent DOWN 150 8; for y in 30 70 120 170; do input motionevent MOVE 156 \$y; done"; sleep 1; n 68b-half; a shell "input motionevent MOVE 158 420; input motionevent UP 158 800"; sleep 3; n 68b-notices; drag 192 820 192 400 150; sleep 1; n 68b-back
    # a picture flies from its place among the others, goes down with the finger, and back there
    a shell mkdir -p /sdcard/DCIM/Camera; for k in $(ls "$O"/*.png | tail -5); do a push "$k" "/sdcard/DCIM/Camera/$(basename "$k")" >/dev/null; done; a shell am broadcast -a android.intent.action.MEDIA_SCANNER_SCAN_FILE -d file:///sdcard/DCIM/Camera >/dev/null; a shell am start -W -n it.astraos.photos/it.astraos.player.Main >/dev/null </dev/null; sleep 5; n 68d-rows; tap 66 262 0; n 68e-flies; sleep 1; n 68f-large; for m in "DOWN 350 750" "MOVE 351 780" "MOVE 353 900" "MOVE 355 1025"; do a shell input motionevent $m </dev/null; done; n 68g-pulled; a shell input motionevent UP 355 1026; sleep 1; n 68h-home
    # the camera is given back when its app is left, comes again with it, and takes a photo then
    cam() { a shell am start -W -n it.astraos.camera/it.astraos.player.Main >/dev/null </dev/null; sleep "$1"; }; cam 6; a shell input keyevent 3; sleep 8; cam 6; n 68i-camera; tap 192 724 5; n 68j-photo; a logcat -d -s Lyra | grep -aE "camera .*(rests|ready|opens)|photo:" | cut -c1-120 | tail -8 | tee "$O/camera.txt"; grep -q "photo: kept" "$O/camera.txt" || echo "walk: NO PHOTO AFTER COMING BACK"; a shell input keyevent 3; sleep 1
    # an app that waits for messages ("stays") goes on when nobody looks, and nothing tells of it
    if [ -s "$B/lista.apk" ]; then a install -r -g "$B/lista.apk" >/dev/null; a shell am start -W -n app.dafare/it.astraos.player.Main >/dev/null; sleep 6; n 69-stays; a shell input keyevent 3; sleep 15; { a shell pidof app.dafare; a shell dumpsys activity services app.dafare | grep -E "ServiceRecord|isForeground|foregroundId"; a logcat -d -s Lyra | grep -i stay; } | tr -d '\r' | tee "$O/stays.txt"; grep -q "isForeground=true" "$O/stays.txt" || echo "walk: AN APP THAT STAYS DOES NOT STAY"; drag 80 10 80 600 250; n 69a-notes; fi
    # MyAstra: a computer with the same astraID, that nobody has joined with this phone. They find each other, and each gets the pictures of the other
    if [ -x "$B/pc" ]; then mkdir -p "$B/pc-home/Pictures/Mare" "$B/pc-got"; cp "$H/../../assets/faces/daisy.jpg" "$B/pc-home/Pictures/Mare/onde.jpg"; printf '#!/bin/sh\nexec "%s/cvd/bin/adb" -s 0.0.0.0:6520 "$@"\n' "$B" > "$B/pc-adb"; chmod +x "$B/pc-adb"
        python3 "$H/../try/market.py" "$B/orbita.apkg" 8791 > "$O/line.txt" 2>&1 & M=$!; a reverse tcp:8791 tcp:8791 >/dev/null; mine; sleep 14; (sleep 22; echo list; echo "photos $B/pc-got"; sleep 24) | ASTRA_PICS="$B/pc-home" ASTRA_ADB="$B/pc-adb" "$B/pc" http://localhost:8791 as "$KEY" Vivobook > "$O/pc.txt" 2>&1
        a shell find /sdcard/Pictures/Computer -type f | tr -d '\r' | tee -a "$O/pc.txt" | grep -q "Mare/onde.jpg" || echo "walk: THE PICTURE OF THE COMPUTER DID NOT COME TO THE PHONE"; ls "$B/pc-got/Phone" 2>/dev/null | tee -a "$O/pc.txt" | grep -q "\.png" || echo "walk: THE PICTURES OF THE PHONE DID NOT COME TO THE COMPUTER"; grep -q '"can":\[[^]]*"notes"' "$O/pc.txt" || echo "walk: THE COMPUTER GETS NO NOTICES"
        a shell am start -W -n it.astraos.photos/it.astraos.player.Main >/dev/null </dev/null; sleep 4; n 69b-computer; a logcat -d -s myastra | tail -25 >> "$O/pc.txt"; grep '"ev":"done"' "$O/pc.txt" | cut -c1-500; kill $M; fi
    a logcat -d -s SysBoard | grep -ao "not done yet: [a-z]*" | sort -u | sed "s/^/walk: /"
    a logcat -d -b crash | grep -aE "FATAL|Process:|Exception|Error|signal|panicked|#0" | head -40 | tee "$O/crash.txt"; return 0
fi
a shell cmd battery unplug >/dev/null; sleep 2; a shell cmd battery set ac 1 >/dev/null; sleep 1; n 14-charge; sleep 1; n 15-charge
# an app of astraOS is opened, put there and started
if [ -s "$B/orbita.apkg" ]; then a push "$B/orbita.apkg" /data/local/tmp/orbita.apkg >/dev/null; a shell chmod 644 /data/local/tmp/orbita.apkg; a shell am start -n it.astraos.sysboard/.Unpack -d file:///data/local/tmp/orbita.apkg >/dev/null; sleep 4; n 16-pack; tap 192 691 6; n 17-packed; tap 192 691 4; n 18-opened; a shell pm list packages it.astraos; a shell input keyevent 3; sleep 2; fi
# MyAstra, PetalDrop and MeChat, which are parts of the system: words from another app wait in PetalDrop for a device; a picker
# gets a window like an app, and gives it back; who is not signed in is asked to, in both
a shell am start -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT Orbita -n it.astraos.beside/it.astraos.my.Share >/dev/null; sleep 6; n 20-petal; tap 280 528 6; n 21-files; back; n 22-back
tap 28 80 2; n 23-settings; tap 120 481 2; n 24-myastra; tap 192 363 4; n 25-signin; tap 36 76 3; n 26-away; a shell input keyevent 3; sleep 2
a shell am start -n it.astraos.mechat/.Main >/dev/null; sleep 9; n 27-mechat; a shell input keyevent 3; sleep 1
# messages of the phone's number: who has them, one that was there, one written to oneself (the pretended network brings it back), one with a code
a shell cmd role get-role-holders android.app.role.SMS; me=$(a shell content query --uri content://telephony/siminfo --projection number | tr -d '\r' | sed -n 's/.*number=\(+*[0-9][0-9]*\).*/\1/p' | head -1); [ -n "$me" ] || me=15551234567; echo "own number: $me"
now=$(date +%s); a shell "content insert --uri content://sms/inbox --bind address:s:+393331234567 --bind body:s:'Ci vediamo alle otto?' --bind read:i:0 --bind date:l:$((now - 7200))000; content insert --uri content://sms/inbox --bind address:s:Poste --bind body:s:'Il tuo codice è 482913' --bind read:i:1 --bind date:l:$((now - 90000))000"
# a message to several people, with a picture's kind of message but only words in it
th=$(a shell "content query --uri 'content://mms-sms/threadID?recipient=%2B393331234567&recipient=%2B393339876543' --projection _id" | tr -d '\r' | sed -n 's/.*_id=\([0-9]*\).*/\1/p' | head -1)
if [ -n "$th" ]; then a shell "content insert --uri content://mms/inbox --bind thread_id:i:$th --bind date:l:$((now - 5000)) --bind msg_box:i:1 --bind m_type:i:132 --bind read:i:1 --bind ct_t:s:application/vnd.wap.multipart.related"; mm=$(a shell "content query --uri content://mms --projection _id --where 'thread_id=$th'" | tr -d '\r' | sed -n 's/.*_id=\([0-9]*\).*/\1/p' | tail -1)
  a shell "content insert --uri content://mms/$mm/part --bind ct:s:text/plain --bind chset:i:106 --bind text:s:'Domani in montagna tutti insieme?'; content insert --uri content://mms/$mm/addr --bind address:s:+393339876543 --bind type:i:137 --bind charset:i:106"; else echo "no thread for several people"; fi
a shell am start -a android.intent.action.SENDTO -d "smsto:$me" --es sms_body Orbita >/dev/null; sleep 6; n 28-write; where
a shell input tap $(cat "$O/at.txt"); sleep 8; n 28a-sent; a shell input keyevent 4; sleep 1; a shell input keyevent 4; sleep 2; n 28b-list; a shell input keyevent 3; sleep 1; a shell content query --uri content://sms --projection address:type:status:read:body; a shell am start -n it.astraos.mechat/.Main >/dev/null; sleep 3; n 28c-again; a shell input keyevent 3; sleep 2;
# one more to oneself, and off to the home screen: its notice has buttons, and is answered where it is
a shell am start -a android.intent.action.SENDTO -d "smsto:$me" --es sms_body Pronti >/dev/null; sleep 6; n 28c-more; where; a shell input tap $(cat "$O/at.txt"); a shell input keyevent 3; sleep 4; n 28d-pop; tap 100 150 2; n 28e-reply; a shell input text Arrivo; sleep 2; n 28f-typed; a shell input keyevent 66; sleep 4; n 28g-gone; a shell content query --uri content://sms --projection type:body | tail -4; drag 80 10 80 600 250; n 28h-notes; drag 192 820 192 400 150
 a shell pidof it.astraos.beside it.astraos.mechat; a shell dumpsys deviceidle | grep -i astraos; a shell settings get secure enabled_notification_listeners; a logcat -d -s myastra:* mechat:* AndroidRuntime:E | tail -30
a shell dumpsys SurfaceFlinger --list | grep -i sysboard | head; a shell dumpsys gfxinfo it.astraos.sysboard | head -20; a shell dumpsys meminfo it.astraos.sysboard | grep -E "TOTAL PSS|TOTAL:" 
# Miria, who comes when the button is held: what the phone does itself, that she has nothing to think with yet, and then a mind of
# one megabyte that only knows children's stories: enough to see that her programs run here
both 1; sleep 3; n 29a-shot; sleep 4; both 3.6; sleep 1; n 29b-power; tap 192 706 2; a shell settings put secure astra_miria_web 0; power 3.6; sleep 4; n 30-miria; a shell input text "what%stime%sis%sit"; a shell input keyevent 66; sleep 2; n 31-time
a shell input text "tell%sme%sa%sstory"; a shell input keyevent 66; sleep 2; n 32-get; a shell input keyevent 4; a shell input keyevent 4; sleep 2
if [ -s "$B/tiny.gguf" ]; then a push "$B/tiny.gguf" /data/local/tmp/light.gguf >/dev/null; a shell 'd=/data/user_de/0/it.astraos.sysboard/files/mind; ls -Zd $d; cp /data/local/tmp/light.gguf $d/light.gguf; chown $(stat -c %u:%g $d) $d/light.gguf; chcon "$(ls -Zd $d | cut -d" " -f1)" $d/light.gguf; ls -lZ $d; ls -lZ /system/system_ext/bin/miria'
  power 3.6; sleep 4; a shell input text "tell%sme%sa%sstory"; a shell input keyevent 66; sleep 3; n 33-thinks; sleep 22; n 34-story; a shell 'tail -c 1500 /data/user_de/0/it.astraos.sysboard/files/mind/said'; a shell ps -A -o PID,PPID,RSS,ARGS | grep -i "miria/" | grep -v grep; a logcat -d | grep -iE "seccomp|SIGSYS|avc: .*(mind|miria)|signal 31" | tail -5; a shell input keyevent 4; a shell input keyevent 4; sleep 1; fi
# the Market: a small server on this computer in the place of ours, over the cable, and an account that only this phone knows. An app of
# astraOS is fetched and opened, taken away, and the same package comes in two parts as Google Play has them; what is not what it says does not
if [ -s "$B/orbita.apkg" ]; then python3 "$H/../try/market.py" "$B/orbita.apkg" 8791 > "$O/market.txt" 2>&1 & M=$!; a reverse tcp:8791 tcp:8791; a shell pm uninstall it.astraos.orbita
  mine; sleep 16
  a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 2; drag 192 700 192 200 180 2; unlock; a shell am start -n it.astraos.sysboard/.Goods >/dev/null; sleep 5; n 35-updates; tap 36 76 5; n 36-market; tap 192 300 1; n 36b-card; tap 348 76 2; n 36c-shut
  # whose phone it is, with the picture that the astraID has; and a page that lets people in with it: the system asks, the page gets a code
  a shell am start -a android.settings.SETTINGS >/dev/null; sleep 4; n 36d-who; tap 192 230 3; n 36e-astraid; a shell input keyevent 3; sleep 2
  a shell "am start -n it.astraos.browser/it.astraos.player.Main -a android.intent.action.VIEW -d 'https://id.astraos.it/enter?client_id=7&redirect_uri=http%3A%2F%2Flocalhost%3A8791%2Fback&response_type=code&scope=openid%20profile%20email&state=s1&nonce=n1&code_challenge=0123456789012345678901234567890123456789012&code_challenge_method=S256'" >/dev/null; sleep 12; n 36f-continue; tap 192 636 6; n 36g-entered; a shell input keyevent 3; sleep 2
  a shell am start -n it.astraos.sysboard/.Goods >/dev/null; sleep 4; tap 36 76 3
  tap 304 576 1; n 37-comes; sleep 14; n 38-here; tap 304 576 7; n 39-open; a shell input keyevent 3; sleep 2; a shell pm uninstall it.astraos.orbita; sleep 3; a shell am start -n it.astraos.sysboard/.Goods >/dev/null; sleep 4; tap 36 76 4
  # from "Google Play": the app in two parts, then its page; at the end of the first page the one of F-Droid that is not what it says
  tap 234 778 3; n 39b-apps; tap 288 418 16; n 40-play; a shell pm path it.astraos.orbita; tap 100 418 5; n 41-page; tap 36 76 3; for i in 1 2 3; do drag 192 700 192 200 200; done; sleep 2; tap 324 669 10; n 42-other; a shell pm list packages -i | grep orbita; a shell input keyevent 4; a shell input keyevent 3; sleep 2; kill $M; cat "$O/market.txt"; a logcat -d -s SysBoard:* | grep -i "market" | tail -12; fi
# an app that somebody wrote in Lyra: put there as Astra Code does it, opened, written in, a second page, and back
if [ -s "$B/lista.apkg" ]; then a push "$B/lista.apkg" /data/local/tmp/lista.apkg >/dev/null; a shell chmod 644 /data/local/tmp/lista.apkg; a shell am start -n it.astraos.sysboard/.Unpack -d file:///data/local/tmp/lista.apkg >/dev/null; sleep 4; n 50-lista; tap 192 691 8; a shell pm path app.dafare
  a shell am start -n app.dafare/it.astraos.player.Main >/dev/null; sleep 9; n 51-lyra; keys; n 52-keys; a shell input text Pane; a shell input keyevent 66; sleep 3; n 53-more; a shell input keyevent 4; sleep 2; n 54-less; tap 356 60 3; n 55-menu; tap 300 105 4; n 56-second; a shell input keyevent 4; sleep 2; n 57-first
  a shell input keyevent 3; sleep 2; n 58-home; a logcat -d -s Lyra | tail -20; a shell dumpsys gfxinfo app.dafare | head -8; a shell dumpsys meminfo app.dafare | grep -E "TOTAL PSS|TOTAL:"
fi
# what Android would ask or show in windows of its own: a computer at the cable, a network, an app to be taken away, a question of an old
# part of Android (its own window, in our dress), a right, a picture of the screen, how loud it is, and to whom something is sent
go() { a shell am start "$@" >/dev/null 2>&1; }; out() { a shell input keyevent 3; sleep 1.5; }
a shell am force-stop it.astraos.weather; for r in FINE COARSE; do a shell pm revoke it.astraos.weather android.permission.ACCESS_${r}_LOCATION; done
go -n it.astraos.sysboard/.AskComputer --es key x --es fingerprints AB:CD:EF:01; sleep 3; n 60-computer; tap 192 200 2
go -n it.astraos.sysboard/.AskNetwork --es ssid Casa --es bssid 00:11; sleep 3; n 60a-network; tap 192 200 2
go -a android.intent.action.DELETE -d package:it.astraos.orbita; sleep 3; n 60b-remove; tap 192 200 2; go -a android.intent.action.DELETE -d package:it.astraos.clock; sleep 3; n 60c-stays; tap 192 200 2
go -n com.android.systemui/.usb.UsbDebuggingActivity --es key x --es fingerprints AB:CD; sleep 4; n 61-window; a shell input keyevent 4; sleep 1; a shell pidof com.android.systemui | sed 's/^/the old bars live: /'
go -a android.intent.action.SEND -t text/plain --es android.intent.extra.TEXT "Ciao"; sleep 4; n 61a-share; tap 192 100 2
go -n it.astraos.weather/it.astraos.player.Main; sleep 9; n 62-right; a shell input keyevent 4; sleep 2; n 62a-weather
a shell input keyevent 24; sleep 0.4; n 63-loud; sleep 3; a shell input keyevent 120; sleep 1; n 63a-shot; sleep 5; a shell content query --uri content://media/external/images/media --projection _display_name:relative_path | tail -2; out
# the screen as a film: from the control centre, three seconds, then the home moves, and the red time ends it
drag 300 10 300 600 250; tap 234 700 2; n 63b-ask; tap 192 704 2; n 63c-three; sleep 4; drag 330 400 40 400 120; drag 40 400 330 400 120; n 63d-red; tap 45 22 4; n 63e-kept; a shell content query --uri content://media/external/video/media --projection _display_name:relative_path:duration:_size | tail -2
f=$(a shell ls "/sdcard/DCIM/Screen?recordings" | tr -d '\r' | tail -1); [ -n "$f" ] && a pull "/sdcard/DCIM/Screen recordings/$f" "$O/screen.mp4" >/dev/null; ls -l "$O/screen.mp4"; out
# our keyboard under the fingers: five letters, the signs, the faces
if a shell pm path it.astraos.notes | grep -q package; then go -n it.astraos.notes/it.astraos.player.Main; sleep 8; n 64-notes; tap 344 117 3; keys; sleep 3; n 64a-keys; for k in "154 705" "286 595" "42 650" "323 595"; do tap $k 0.4; done; sleep 1; n 64b-typed; tap 30 760 1.5; n 64c-signs; hide; a shell input keyevent 4; sleep 1; out; fi
# a page that wants a name and a password: a new one is asked about, and offered the next time
mkdir -p "$B/door"; cat > "$B/door/index.html" <<'H'
<!doctype html><meta name=viewport content="width=device-width"><title>Orbita</title><style>body{margin:0;font:22px sans-serif}input,button{display:block;box-sizing:border-box;width:92%;margin:16px 4%;height:130px;font-size:24px;padding:0 20px}</style><form action="in.html"><input name=user placeholder="E-mail"><input name=word type=password placeholder="Password"><button>Entra</button></form>
H
echo '<!doctype html><meta name=viewport content="width=device-width"><title>Orbita</title><h1>Dentro</h1>' > "$B/door/in.html"
python3 -m http.server 8099 --bind 127.0.0.1 -d "$B/door" > /dev/null 2>&1 & W=$!; a reverse tcp:8099 tcp:8099 >/dev/null
if a shell pm path it.astraos.browser | grep -q package; then door() { go -a android.intent.action.VIEW -d http://localhost:8099/index.html -n it.astraos.browser/it.astraos.player.Main; sleep "$1"; }
door 9; n 64d-page; tap 192 130; keys; a shell input text anna@example.org; tap 192 276 3; n 64e-new; a shell input text Vento-e-mare-7; sleep 3; a shell input keyevent 66; sleep 4; n 64f-keep; tap 192 648 3
door 5; tap 192 276; keys; sleep 1; n 64g-offered; tap 90 526 2; n 64h-put; a logcat -d -s SysBoard | tr -d '\r' | grep -i "password" | tail -4; hide; out; fi; kill $W
go -a android.settings.CREDENTIAL_PROVIDER; sleep 4; n 64i-keys; tap 192 200; keys; a shell input text 280419; sleep 1; n 64j-code; a shell input keyevent 66; sleep 4; n 64k-list; hide; out
# the pages of the settings that other apps ask for
for x in WIFI BLUETOOTH NETWORK_OPERATOR VPN DISPLAY SOUND APPLICATION INPUT_METHOD LOCATION_SOURCE BATTERY_SAVER DATE PRIVACY SYNC; do go -a android.settings.${x}_SETTINGS; sleep 4; n "65-$x"; done; out
# another picture behind everything, dark and lit: the clock and the names have to be read on both
go -a android.intent.action.SET_WALLPAPER; sleep 8; n 65w-walls; tap 303 256 4; n 65x-taken; out; n 65y-bloom; a shell cmd uimode night no >/dev/null; sleep 5; n 65z-light; go -a android.settings.SETTINGS; sleep 5; n 65z-settings; out; a shell cmd uimode night yes >/dev/null; sleep 4
# the screen of a phone that rests, and how it comes back
go -a android.settings.LOCK_SCREEN_SETTINGS; sleep 5; n 65-clockface; tap 252 334 2; tap 310 420 2; n 65-clockface-put; a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 2; n 65-clock-lock; unlock; out
# calls that were, one of them missed; who called is blocked, and is on the list of the settings
T=$(($(date +%s) * 1000)); call() { a shell content insert --uri content://call_log/calls --bind number:s:"$1" --bind type:i:"$2" --bind date:l:$((T - $3 * 60000)) --bind duration:i:"$4" --bind new:i:0 2>&1 | head -2; }; call 3331234567 1 9 312; call 0255501470 3 52 0; call 0255501470 3 54 0; call 3337654321 2 190 65; call 0255501470 6 1500 0
if a shell pm path it.astraos.calls | grep -q package; then a shell am start -n it.astraos.calls/it.astraos.player.Main >/dev/null 2>&1; sleep 9; n 65-recents; drag 150 200 150 200 900 3; n 65-recents-menu; out; fi
go -a android.settings.CALL_SETTINGS; sleep 5; n 65-calls; tap 192 370 2; keys; a shell input text 0255501470; sleep 1; a shell input keyevent 66; sleep 3; n 65-calls-blocked; a shell content query --uri content://com.android.blockednumber/blocked 2>&1 | head -3; hide; out
# the clock for the bedside, as the phone opens it by itself at the charger, over the lock
a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 2; a shell "am start -a bed -n it.astraos.clock/it.astraos.player.Main --es files '[\"bed\"]'" >/dev/null 2>&1; sleep 9; n 65-bed; a shell input swipe 1000 360 300 360 200; sleep 2; n 65-bed-month; a shell dumpsys window | grep -aE "mCurrentFocus|mDreamingLockscreen" | head -3; a shell dumpsys battery unplug; sleep 6; n 65-bed-off; a shell dumpsys battery reset; unlock; out
a shell settings put secure doze_always_on 1; a shell am broadcast -a none >/dev/null; go -a android.settings.DISPLAY_SETTINGS; sleep 5; n 65-display; drag 192 700 192 200 300 2; n 65-display-below; a shell input keyevent 223; sleep 5; n 65-rests; a shell dumpsys power | grep -aE "mWakefulness=|mDozeScreenState" | head -3; a shell dumpsys display | grep -a "mScreenState=" | head -2; a logcat -d -s SysBoard | grep -a "the screen rests\|oze" | tail -4; a shell input keyevent 224; sleep 2; n 65-awake; a shell settings put secure doze_always_on 0; drag 192 700 192 200 180 2; unlock; out
net; table
# every app of the system, as it opens
for x in browser calculator calendar camera clock contacts calls files mail music notes photos preview videos weather; do go -n it.astraos.$x/it.astraos.player.Main; sleep 7; n "66-$x"; out; done
go -a android.intent.action.VIEW_DOWNLOADS; sleep 7; n 66a-downloads; out
go -a android.settings.action.APP_USAGE_SETTINGS; sleep 6; n 66b-time; out
# a film: with its buttons, alone on the screen, on its side, with what our two strips do there; then upright again
a shell mkdir -p /sdcard/Movies; for f in film.mp4 film.mkv; do a push "$H/../try/$f" /sdcard/Movies/ >/dev/null; done; sleep 3
turn() { a shell settings put system accelerometer_rotation 0; a shell settings put system user_rotation "$1"; sleep "${2:-4}"; }
go -n it.astraos.videos/it.astraos.player.Main; sleep 7; n 66b-films; tap 100 215 4; n 66c-film; sleep 4; n 66d-alone; turn 1; n 66e-side; drag 700 3 700 220 250 2; n 66f-centre; a shell input keyevent 4; sleep 2; drag 200 3 200 220 250 2; n 66g-notices; a shell input keyevent 4; sleep 2; n 66h-back; drag 416 381 416 150 200 3; n 66i-home; turn 0; n 66j-upright; out
# the clients that people get from the Market: as they open, and what comes when one goes on from there
if [ -d "$B/clients" ]; then for f in "$B"/clients/*.apk; do x=$(basename "$f" -for-astraos.apk); x=${x%.apk}; case $(basename "$f") in books.apk|cards.apk|chess.apk|compass.apk|editor.apk|lens.apk|maps.apk|podcasts.apk|reminders.apk|steps.apk|stickies.apk|tips.apk|translate.apk|voice.apk) p="it.astraos.$x";; *-for-astraos.apk) p="app.$(echo "$x" | tr - _)_for_astraos";; *) p="app.$x";; esac; a install -r -g "$f" >/dev/null 2>&1 || echo "$x: not installed"; [ "$x" = vlc ] && a shell appops set "$p" MANAGE_EXTERNAL_STORAGE allow; go -n "$p/it.astraos.player.Main"; sleep 9; n "67-$x"
    case $x in youtube|twitch) tap 190 420 14; n "67-$x-on"; a shell input keyevent 4; sleep 3; n "67-$x-small" ;; soundcloud) tap 150 250 9; n "67-$x-on"; tap 150 690 4; n "67-$x-song" ;; vlc) tap 149 766 2; n "67-$x-films"; tap 100 285 5; n "67-$x-film"; sleep 25; n "67-$x-alone"; turn 1; n "67-$x-side"; turn 0 ;; books|cards|chess|compass|editor|lens|maps|podcasts|reminders|steps|stickies|tips|translate|voice|plex|home-assistant|double|flashcards|focus|habits|mines|sketch|solitaire|sudoku) ;; *) tap 192 770 16; n "67-$x-on" ;; esac; out; a shell am force-stop "$p"; done
  a shell input keyevent 3; sleep 2; n 68-home; a logcat -d -s Lyra | tail -40; fi
# the phone is shut: help without the code (a number that is none for it), and what may be seen over the lock: the camera, a call, an alarm; each
# of them is pushed away, and the lock is there again
a shell input keyevent 3; sleep 1; a shell input keyevent 223; sleep 3; a shell input keyevent 224; sleep 3; drag 192 700 192 200 180 2; tap 92 $((PAD + 273)) 2; n 70-help; tap 92 300; tap 92 300; tap 192 648 2; n 70b-none; tap 92 648 1; a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 3
tap 315 755 9; n 71-camera; a shell dumpsys window | grep -m2 -E "mOccluded|isKeyguardShowing"; drag 192 826 192 400 200 3; n 71b-away; a shell am start -a talk -n it.astraos.calls/it.astraos.player.Main >/dev/null; sleep 7; n 72-call; drag 192 826 192 400 200 3
a shell am start -a due:x -n it.astraos.clock/it.astraos.player.Main --es files '\[\"timers\"\]' >/dev/null; sleep 7; n 73-alarm; a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 3; n 73b-lit; drag 192 700 192 200 180 2; unlock; n 74-home
# what it costs when nobody does anything: the home screen, then the dark
for x in notes weather calculator photos mail music; do go -n "it.astraos.$x/it.astraos.player.Main"; sleep 8; echo "at rest, $x:"; a shell top -b -n 2 -d 5 -o PID,%CPU,RES,ARGS | grep -a "sysboard\|it.astraos.$x" | tail -2; done
go -a android.settings.WIFI_SETTINGS; sleep 6; echo "at rest, settings:"; a shell top -b -n 2 -d 5 -o PID,%CPU,RES,ARGS | grep -a "sysboard" | tail -1
out; sleep 6; echo "at rest, home:"; a shell top -b -n 2 -d 10 -o PID,%CPU,RES,ARGS | grep -a "sysboard\|surfaceflinger\|system_server" | tail -3; a logcat -d -s SysBoard | grep -a "frames, " | tail -3; a shell input keyevent 223; sleep 6; echo "at rest, dark:"; a shell top -b -n 2 -d 10 -o PID,%CPU,RES,ARGS | grep -a "sysboard\|surfaceflinger\|system_server" | tail -3; a shell input keyevent 224; sleep 2; unlock
a logcat -d -b crash | grep -aE "FATAL|Process:|Exception|Error" | head -40; a shell settings get secure theme_customization_overlay_packages; a shell cmd overlay list | grep -iE "astra|x\] .*systemui" | head
# astra platform-tools: without adb, over the line of their own
if [ -x "$B/astra" ]; then A="$B/astra -p 127.0.0.1:6520"; export ASTRA_KEY="$B/astra.key"; { $A look; $A drivers; head -c 3000000 /dev/urandom > "$B/some"; $A put "$B/some" /data/local/tmp/; $A get /data/local/tmp/some "$B/back"; cmp "$B/some" "$B/back" && echo "a file there and back: the same"; $A shell "echo said; exit 7"; echo "and it ended with $?"; $A install "$B/orbita.apkg"; } 2>&1 | tee "$O/astra.txt"; fi
# somebody who touches everything: what goes down is told
a logcat -b crash -c; for x in mechat sysboard notes photos files calendar clock contacts calls videos music browser; do a shell am force-stop "it.astraos.$x" 2>/dev/null; [ "$x" = sysboard ] && sleep 4; timeout 90 ./bin/adb -s 0.0.0.0:6520 shell monkey -p "it.astraos.$x" --pct-syskeys 0 --pct-anyevent 0 --ignore-security-exceptions --throttle 120 -s 7 220 2>&1 | grep -aE "CRASH|ANR|Exception|aborted|Events injected" | head -5 | sed "s/^/monkey $x: /"; done
sleep 3; n 90-after; a logcat -d -b crash | grep -aE "FATAL|Process:|Exception|Error|signal|panicked|#0" | head -60
