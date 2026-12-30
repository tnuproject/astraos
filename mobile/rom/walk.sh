# What is looked at (read by try.sh): a, n and S are there. The screen has 720 x 1560 dots, 1.875 for a point:
# fewer than a phone has, because the processor draws them all here.
p() { awk "BEGIN{printf \"%d\", $1*1.875}"; }
tap() { a shell input tap $(p $1) $(p $2); sleep "${3:-1}"; }
drag() { a shell input swipe $(p $1) $(p $2) $(p $3) $(p $4) "$5"; sleep "${6:-1.2}"; }
digits() { for d in $(echo "$1" | sed 's/./& /g'); do case $d in 0) x=192; y=$(($2 + 273));; *) x=$((92 + (d - 1) % 3 * 100)); y=$(($2 + (d - 1) / 3 * 91));; esac; tap $x $y 0.7; done; }
next() { tap 192 771 2.5; }; skip() { tap 325 75 2.5; }
a shell settings put secure show_ime_with_hard_keyboard 1; a shell setprop log.tag.SysBoard DEBUG
# the first meeting, page after page: the button is always at the same place
sleep 14; a shell input keyevent 224; sleep 2; n 00-hello; next; n 00a-lang; next; n 00b-region; next; n 00c-zone; next; n 00d-sim; next; n 00e-wifi; next; n 00f-id; tap 192 338 3; n 00g-keys; a shell input keyevent 111; sleep 1; skip
n 00h-code; digits 280419 434; sleep 2; n 00i-again; digits 280419 434; sleep 4; n 00j-finger; skip; n 00k-place; next; n 00l-terms; next; n 00m-moves; next; n 00n-done; next; sleep 2; n 01-first
# dark and lit again: now the code is asked for
a shell input keyevent 223; sleep 2; a shell input keyevent 224; sleep 2; n 02-lock; drag 192 700 192 200 180 2; n 02a-pad; digits 280419 317; sleep 3; n 03-home; a shell dumpsys trust | head -12
drag 300 10 300 600 250; n 04-control; drag 192 820 192 400 150; drag 80 10 80 600 250; n 05-notes; drag 192 820 192 400 150
drag 192 300 192 650 200; n 06-search; a shell input text set; sleep 2; n 07-found; a shell input keyevent 4; sleep 1
drag 330 400 40 400 120; n 08-page2; drag 330 400 40 400 120; n 09-gallery; drag 40 400 330 400 120; drag 40 400 330 400 120; drag 40 400 330 400 120; n 10-left; drag 330 400 40 400 120
a shell am start -a android.settings.SETTINGS >/dev/null; sleep 14; n 11-settings; drag 192 826 192 500 700; n 12-switcher; a shell input keyevent 3; sleep 2; n 13-home
a shell cmd battery unplug >/dev/null; sleep 2; a shell cmd battery set ac 1 >/dev/null; sleep 1; n 14-charge; sleep 1; n 15-charge
# an app of astraOS is opened, put there and started
if [ -s "$B/orbita.apkg" ]; then a push "$B/orbita.apkg" /data/local/tmp/orbita.apkg >/dev/null; a shell chmod 644 /data/local/tmp/orbita.apkg; a shell am start -n it.astraos.sysboard/.Unpack -d file:///data/local/tmp/orbita.apkg >/dev/null; sleep 4; n 16-pack; tap 192 691 6; n 17-packed; tap 192 691 4; n 18-opened; a shell pm list packages it.astraos; a shell input keyevent 3; sleep 2; fi
a shell dumpsys SurfaceFlinger --list | grep -i sysboard | head; a shell dumpsys gfxinfo it.astraos.sysboard | head -20; a shell dumpsys meminfo it.astraos.sysboard | grep -E "TOTAL PSS|TOTAL:" 
