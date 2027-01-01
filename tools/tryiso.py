#!/usr/bin/env python3
"""Installs astraOS from an ISO on an empty disk, as a person would do it, and
starts the disk without the ISO.

    tools/tryiso.py FILE.iso PICTURES [--bios | --beside | --look | --elsewhere] [--keep DISK] [--slow]

The computer is QEMU (with KVM if there is one), the stick is a USB one, and the
buttons are pressed with a mouse. It ends well only if the installed disk starts
by itself and shows its first screen. Pictures of every page are left in PICTURES.
With --beside there is something like Windows on the disk (tools/windisk.py): it
has to be able to start afterwards, by choice and by itself, and to have its files.
An image for 64-bit ARM (-aarch64 in its name) gets such a computer. With --look it
is only started, and there are pictures of what one sees first; with --elsewhere too, but by a
program on another disk, as OpenCore does on a Mac (startup/other.c). With --disk the file is a
disk that something is on already, and that has to start (tools/trymove.sh). Without KVM (or with
--slow) everything takes about ten times as long.
Needs qemu-system-x86_64 or qemu-system-aarch64, and OVMF, AAVMF or edk2 for UEFI.
"""
import glob, json, os, re, shutil, socket, struct, subprocess, sys, tempfile, time, zlib

W, H = 1600, 1000
ARM = any("-aarch64" in os.path.basename(a) for a in sys.argv[1:2])
# (without it UEFI needs ten minutes for a USB stick: then it is a disk like others.
# A Mac has the same for its own kind of processor)
SAME = os.uname().machine in (("aarch64", "arm64") if ARM else ("x86_64",)); HVF = SAME and sys.platform == "darwin"
KVM = (SAME and os.access("/dev/kvm", os.W_OK) or HVF) and "--slow" not in sys.argv

class Machine:
    def __init__(self, dir, drives, uefi):
        self.dir, self.sock = dir, os.path.join(dir, "q")
        if os.path.exists(self.sock): os.remove(self.sock)
        a = ["qemu-system-aarch64", "-M", "virt,gic-version=3", "-device", f"virtio-gpu-pci,xres={W},yres={H}"] if ARM else ["qemu-system-x86_64", "-M", "q35", "-vga", "none", "-device", f"VGA,xres={W},yres={H},vgamem_mb=64"]
        a += ["-m", "6G", "-smp", "4", "-display", "none", "-serial", "file:" + os.path.join(dir, "serial.txt"), "-qmp", f"unix:{self.sock},server=on,wait=off", "-device", "qemu-xhci", "-device", "usb-tablet", "-device", "usb-kbd", "-nic", "none"]
        a += ["-accel", "hvf" if HVF else "kvm", "-cpu", "host"] if KVM else ["-accel", "tcg,thread=multi", "-cpu", "cortex-a76" if ARM else "max"]
        # (one file, or the program and what it remembers)
        for i, f in enumerate(uefi or []): a += ["-drive", f"if=pflash,format=raw,unit={i},readonly={'off' if i else 'on'},file={f}"]
        self.p = subprocess.Popen(a + drives, stdin=subprocess.DEVNULL)
        for _ in range(100):
            try: self.s = socket.socket(socket.AF_UNIX); self.s.connect(self.sock); break
            except OSError: time.sleep(.1)
        self.f = self.s.makefile("rw"); self.f.readline(); self.ask("qmp_capabilities")
    def ask(self, what, **a):
        self.f.write(json.dumps({"execute": what, "arguments": a}) + "\n"); self.f.flush()
        while True:
            l = self.f.readline()
            if not l: raise SystemExit("the machine has stopped")
            r = json.loads(l)
            if "return" in r or "error" in r: return r
    def key(self, k): self.ask("send-key", keys=[{"type": "qcode", "data": k}]); time.sleep(.2)
    def click(self, x, y):
        self.ask("input-send-event", events=[{"type": "abs", "data": {"axis": n, "value": int(v * 32767 / m)}} for n, v, m in (("x", x, W), ("y", y, H))]); time.sleep(.4)
        for d in (True, False): self.ask("input-send-event", events=[{"type": "btn", "data": {"button": "left", "down": d}}]); time.sleep(.12)
        self.ask("input-send-event", events=[{"type": "abs", "data": {"axis": n, "value": 300}} for n in "xy"])
    def look(self):
        """The picture on the screen: (w, h, rgb)"""
        f = os.path.join(self.dir, "s.ppm"); self.ask("screendump", filename=f); time.sleep(.3)
        b = open(f, "rb").read(); m = re.match(rb"P6\s+(\d+)\s+(\d+)\s+\d+\s", b)
        return int(m[1]), int(m[2]), b[m.end():]
    def stop(self): self.p.terminate(); self.p.wait()

def save(p, to):
    w, h, px = p; raw = b"".join(b"\0" + px[y * w * 3:(y + 1) * w * 3] for y in range(h)); part = lambda t, d: struct.pack(">I", len(d)) + t + d + struct.pack(">I", zlib.crc32(t + d))
    open(to, "wb").write(b"\x89PNG\r\n\x1a\n" + part(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0)) + part(b"IDAT", zlib.compress(raw, 6)) + part(b"IEND", b""))
    return os.path.getsize(to)

def firmware():
    for f in ["/usr/share/AAVMF/AAVMF_CODE.fd", "/opt/homebrew/share/qemu/edk2-aarch64-code.fd", "/usr/share/qemu/edk2-aarch64-code.fd"] if ARM else ["/usr/share/ovmf/OVMF.fd", "/usr/share/OVMF/OVMF.fd", "/opt/homebrew/share/qemu/edk2-x86_64-code.fd", "/usr/share/qemu/edk2-x86_64-code.fd"]:
        if os.path.exists(f): return [f]
    sys.exit("there is no UEFI for the machine (ovmf)")
def remembers(d):
    for f, v in [("/usr/share/AAVMF/AAVMF_CODE.fd", "/usr/share/AAVMF/AAVMF_VARS.fd"), ("/opt/homebrew/share/qemu/edk2-aarch64-code.fd", "/opt/homebrew/share/qemu/edk2-arm-vars.fd")] if ARM else [("/usr/share/OVMF/OVMF_CODE_4M.fd", "/usr/share/OVMF/OVMF_VARS_4M.fd"), ("/opt/homebrew/share/qemu/edk2-x86_64-code.fd", "/opt/homebrew/share/qemu/edk2-i386-vars.fd")]:
        if os.path.exists(f) and os.path.exists(v): shutil.copyfile(v, d + "/vars"); return [f, d + "/vars"]
    sys.exit("there is no UEFI with variables for the machine (ovmf)")

def main():
    a = sys.argv[1:]; bios = "--bios" in a; beside = "--beside" in a; keep = a[a.index("--keep") + 1] if "--keep" in a else None
    iso, out = a[0], a[1]; os.makedirs(out, exist_ok=True); d = tempfile.mkdtemp(prefix="tryiso"); disk = keep or os.path.join(d, "disk"); n = [0]; slow = 1 if KVM else 10 if ARM else 6
    if beside: sys.path.insert(0, os.path.dirname(os.path.abspath(__file__))); import windisk; windisk.make(disk, 80)
    elif "--disk" not in a:
        with open(disk, "wb") as f: f.truncate(30 << 30)
    uefi = None if bios else remembers(d) if beside else firmware(); drive = ["-drive", f"if=none,id=d,file={disk},format=raw,cache=unsafe", "-device", "ide-hd,bus=ide.1,drive=d,serial=try,bootindex=1" if bios else "nvme,drive=d,serial=try,bootindex=1"] # (a BIOS does not start from NVMe)
    def shot(m, name): n[0] += 1; p = m.look(); s = save(p, f"{out}/{n[0]:02}-{name}.png"); print(f"{n[0]:02} {name}: {s >> 10} KiB", flush=True); return p, s
    def there(m, name, least, secs):
        """Waits until there is more on the screen than a plain colour."""
        end = time.time() + secs
        while time.time() < end:
            time.sleep(3)
            if m.p.poll() is not None: sys.exit("the machine has stopped")
            p = m.look(); s = save(p, d + "/x.png")
            if s > least: time.sleep(4 * slow); return shot(m, name)
        shot(m, name); sys.exit(f"{name}: nothing to see after {secs} s")
    # the button on the right can be pressed (while it works there is none: it comes back when it has ended, well or not)
    def ended(p): w, _, px = p; o = (int(H / 2 + 300 - 24 - 17) * w + int(W / 2 + 350 - 38 - 8)) * 3; r, g, b = px[o:o + 3]; return r > 180 and g < 60 and b > 70
    if "--look" in a or "--elsewhere" in a:
        first = []
        if "--elsewhere" in a:
            e = d + "/other"; os.makedirs(e + "/EFI/BOOT"); c = os.path.join(os.path.dirname(os.path.dirname(os.path.abspath(__file__))), "startup/other.c")
            subprocess.run(["zig", "cc", "-target", "x86_64-uefi", "-O2", "-ffreestanding", "-fno-stack-protector", "-fshort-wchar", "-mno-red-zone", "-nostdlib", "-Wl,-e,EfiMain", "-o", e + "/EFI/BOOT/BOOTX64.EFI", c], check=True)
            subprocess.run(["xorriso", "-osirrox", "on", "-indev", iso, "-extract", "/EFI/BOOT/BOOTX64.EFI", e + "/started.efi"], check=True, stderr=subprocess.DEVNULL); os.chmod(e + "/started.efi", 0o644)
            first = ["-drive", f"if=none,id=o,format=raw,file=fat:rw:{e}", "-device", "ide-hd,drive=o,bootindex=0"]
        m = Machine(d, [*first, "-drive", f"if=none,id=i,file={iso},format=raw,readonly=on", "-device", f"virtio-blk-pci,drive=i,bootindex={1 if first else 0}"], uefi)
        try: there(m, "language", 30000, 60 * slow); m.key("ret"); time.sleep(3 * slow); shot(m, "home")
        finally: m.stop(); shutil.copyfile(d + "/serial.txt", out + "/serial.txt"); shutil.rmtree(d, ignore_errors=True)
        # (if the program on the other disk does not work, the firmware goes on to the image by itself: that proves nothing)
        t = open(out + "/serial.txt", errors="replace").read()
        if first and ("failed to" in t or t.count("BdsDxe: starting") != 1): sys.exit("it was not started by the program on the other disk")
        return
    if "--disk" in a:
        m = Machine(d, [x.replace(f"file={disk},", f"file={iso},") for x in drive], uefi); was = None; end = time.time() + 420 * slow
        try:
            # (an update works before the first page comes: a picture of each step)
            while time.time() < end:
                time.sleep(2); p = m.look(); s = save(p, d + "/x.png")
                if s != was and n[0] < 60: shot(m, "start")
                was = s
                if s > 30000: time.sleep(4 * slow); shot(m, "installed"); print("the disk starts"); return
            sys.exit("the disk does not start")
        finally: m.stop(); shutil.copyfile(d + "/serial.txt", out + "/serial.txt"); shutil.rmtree(d, ignore_errors=True)
    m = Machine(d, ["-drive", f"if=none,id=i,file={iso},format=raw,snapshot=on", "-device", "usb-storage,drive=i,removable=on,bootindex=0" if KVM else "virtio-blk-pci,drive=i,bootindex=0" if ARM else "ide-hd,drive=i,bootindex=0"] + drive, uefi)
    try:
        cx, cy = W / 2, H / 2; nxt = lambda: m.click(cx + 350 - 38 - 50, cy + 300 - 24 - 17)
        there(m, "language", 30000, 60 * slow); m.key("ret"); time.sleep(3 * slow); shot(m, "home")
        # the first line is "Install astraOS": the disk is empty
        m.click(cx, cy - 90); time.sleep(4 * slow); shot(m, "where"); nxt(); time.sleep(3 * slow)
        if beside:
            # it looks at the disk, and then "Install beside Windows" is chosen already
            for _ in range(40):
                if ended(m.look()): break
                time.sleep(3)
            time.sleep(slow); p, _ = shot(m, "how")
            if not ended(p): sys.exit("nothing can be installed beside Windows")
            nxt(); time.sleep(3 * slow)
        shot(m, "sure")
        m.click(cx - 350 + 38 + 9, cy + 218); time.sleep(slow); shot(m, "agreed"); nxt(); end = time.time() + 900 * slow
        time.sleep(5 * slow); k = 0; was, since = None, time.time()
        while time.time() < end:
            p = m.look(); wrote = os.stat(disk).st_blocks * 512; k += 1
            if ended(p): break
            # (the bar and the disk stand still: the machine hangs)
            if (p[2], wrote) != was: was, since = (p[2], wrote), time.time()
            elif time.time() - since > 180 * slow: shot(m, "stuck"); sys.exit(f"the installation hangs, with {wrote >> 20} MiB on the disk")
            if k % 4 == 1: shot(m, "work"); print(f"   on the disk: {wrote >> 20} MiB", flush=True)
            time.sleep(5 * slow)
        shot(m, "end"); print(f"   on the disk: {wrote >> 20} MiB", flush=True)
        # (for ARM there are no packages for games beside it)
        if wrote < (900 << 20 if ARM else 3 << 30): sys.exit("nothing was installed: look at the last picture")
    finally: m.stop()
    if beside: two(d, [x.replace(",bootindex=1", "") for x in drive], uefi, shot, there, slow); bad = windisk.check(disk); shutil.rmtree(d, ignore_errors=True); sys.exit("Windows' files are not what they were" if bad else 0)
    m = Machine(d, drive, uefi)
    try: there(m, "installed", 30000, 90 * slow); print("the installed disk starts")
    finally: m.stop(); shutil.rmtree(d, ignore_errors=True)

def two(d, drive, uefi, shot, there, slow):
    """The computer with two systems: each is chosen once, and the last one starts by itself."""
    def windows(p): w, h, px = p; return all(px[o:o + 3] == b"\x00\x78\xd7" for o in ((h // 4 * w + w // 3) * 3, (h // 2 * w + w // 2) * 3, (h * 9 // 10 * w + w // 5) * 3))
    for name, key in (("windows", "2"), ("windows again", None), ("astraos", "1")):
        m = Machine(d, drive, uefi)
        try:
            end = time.time() + 60 * slow; seen = 0
            while True:
                p = m.look()
                if windows(p): shot(m, name); print(f"{name}: it starts"); break
                # (what is shown before: tiles on black, once with the seconds that are left)
                if seen < 3 and save(p, d + "/x.png") > 12000: seen += 1; shot(m, f"{name} choice")
                if key and seen: m.key(key); key = None
                if name == "astraos" and seen and not key: time.sleep(5 * slow); there(m, "installed", 30000, 90 * slow); print("astraOS starts"); break
                if time.time() > end: shot(m, name); sys.exit(f"{name}: it does not start")
                time.sleep(.5)
        finally: m.stop()
if __name__ == "__main__": main()
