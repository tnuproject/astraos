#!/bin/sh
# Lays Debian out with our own package in it, and packs it as one file. Runs in
# a debian:trixie of its own as root (tools/image.sh):
#     root.sh astraos_V_ARCH.deb OUT [test] [MORE.deb…]
# OUT gets root.sqfs, vmlinuz, initrd.img and packages.list. With "test" there
# is a console on the serial line, for root without a password (tools/tryiso.py).
set -e
here=$(cd "$(dirname "$0")" && pwd); deb=$(realpath "$1"); out=$(realpath "$2"); r=/var/tmp/astra-root; try=$3; more=$(shift 2; shift; echo "$*"); export DEBIAN_FRONTEND=noninteractive LC_ALL=C
apt-get update -q >/dev/null; apt-get install -yq --no-install-recommends mmdebstrap squashfs-tools zstd ca-certificates >/dev/null
mmdebstrap --quiet --variant=minbase --include=ca-certificates trixie "$r" "deb http://deb.debian.org/debian trixie main"
# (what decides where packages come from, what of them is laid out and that nothing is started)
rm -f "$r/etc/apt/sources.list"; for f in etc/apt/sources.list.d/debian.sources etc/apt/preferences.d/astra etc/apt/apt.conf.d/90astra etc/dpkg/dpkg.cfg.d/astra etc/initramfs-tools/conf.d/astra usr/sbin/policy-rc.d; do mkdir -p "$r/$(dirname $f)"; cp -p "$here/root/$f" "$r/$f"; done
in_() { chroot "$r" "$@"; }
mount -t proc proc "$r/proc"; mount --rbind /sys "$r/sys"; mount --make-rslave "$r/sys"; mount --rbind /dev "$r/dev"; mount --make-rslave "$r/dev"; mount -t tmpfs tmpfs "$r/run"
cp /etc/resolv.conf "$r/etc/resolv.conf"; echo astra > "$r/etc/hostname"; printf '127.0.0.1\tlocalhost\n127.0.1.1\tastra\n::1\tlocalhost ip6-localhost ip6-loopback\n' > "$r/etc/hosts"
in_ apt-get update -q; mkdir -p "$r/var/tmp/ours"; cp "$deb" "$r/var/tmp/ours/astraos.deb"; for f in $more; do cp "/w/$f" "$r/var/tmp/ours/"; done; chmod -R a+rX "$r/var/tmp/ours"
in_ apt-get install -yq --no-install-recommends -o Dpkg::Options::=--force-confnew -o Dpkg::Use-Pty=0 -o APT::Sandbox::User=root $(cd "$r" && ls var/tmp/ours/*.deb | sed "s|^|/|") > "$out/apt.log" 2>&1 || { tail -60 "$out/apt.log"; exit 1; }
in_ apt-get -yq -o Dpkg::Use-Pty=0 upgrade >> "$out/apt.log"; rm -r "$r/var/tmp/ours"
# the languages of the system; others are made when somebody chooses them (astrad)
for l in en_US en_GB it_IT tr_TR es_ES fr_FR de_DE pt_PT pt_BR pl_PL es_MX es_AR ru_RU uk_UA ja_JP ko_KR zh_CN zh_TW; do echo "$l.UTF-8 UTF-8"; done > "$r/etc/locale.gen"; in_ locale-gen > /dev/null
# nobody is here yet, nobody can sign in as root, and this computer has no number yet
in_ usermod -p '!' root; : > "$r/etc/machine-id"; rm -f "$r/var/lib/dbus/machine-id"; ln -s /etc/machine-id "$r/var/lib/dbus/machine-id"; : > "$r/etc/issue"; : > "$r/etc/issue.net"; : > "$r/etc/motd"; rm -f "$r"/etc/ssh/ssh_host_*
printf '# written when astraOS is installed\n' > "$r/etc/fstab"; ln -sf /run/NetworkManager/resolv.conf "$r/etc/resolv.conf"; ln -sf ../proc/self/mounts "$r/etc/mtab" 
in_ update-mime-database /usr/share/mime 2>/dev/null || true; in_ fc-cache -s >/dev/null 2>&1 || true
# Flathub is known from the start (/etc/flatpak/remotes.d)
in_ flatpak remotes --system | grep flathub
if [ "$try" = test ]; then
	in_ usermod -p '' root; t=ttyS0; [ -e "$r/usr/lib/grub/x" ] || case $(in_ dpkg --print-architecture) in arm64) t=ttyAMA0;; esac
	printf '[Service]\nDescription=Test console\nExec=/bin/sh -c "cd /root; export HOME=/root USER=root TERM=dumb; exec setsid -w -c /bin/bash -l </dev/%s >/dev/%s 2>&1"\nRestart=always\n' $t $t > "$r/System/Library/Astra/services/test.service"
fi
# (name, version, size, where it is from, its source, licences: tools/licences.py)
in_ dpkg-query -W -f '${Package}\t${Version}\t${Installed-Size}\t${Homepage}\t${source:Package}\t${source:Version}\n' | in_ python3 -c '
import re, sys
for l in sys.stdin:
    f = l.rstrip("\n").split("\t")
    try: t = open("/usr/share/doc/%s/copyright" % f[0], errors="replace").read()
    except OSError: t = ""
    v = []
    for m in re.findall(r"(?m)^License:[ \t]*(\S.*)$", t) or re.findall(r"/usr/share/common-licenses/([A-Za-z0-9.-]*[A-Za-z0-9])", t):
        if m not in v and len(m) < 60: v.append(m)
    print("\t".join(f + [", ".join(v[:12])]))' > "$out/packages.list"
cp "$r"/boot/vmlinuz-* "$out/vmlinuz"; cp "$r"/boot/initrd.img-* "$out/initrd.img"
in_ apt-get clean; rm -rf "$r"/var/lib/apt/lists/* "$r"/var/cache/apt/*.bin "$r"/var/cache/debconf/*-old "$r"/var/log/*.log "$r"/var/log/apt "$r"/var/cache/man "$r"/tmp/* "$r"/root/.cache
mountpoint -q "$r/run" && umount "$r/run"; umount -l "$r/dev" "$r/sys" "$r/proc"
du -xsm "$r" | cut -f1 | tee "$out/root.size"; rm -f "$out/root.sqfs"; mksquashfs "$r" "$out/root.sqfs" -noappend -comp zstd -Xcompression-level "${LEVEL:-19}" -b 512K -quiet -no-progress
ls -la "$out"
