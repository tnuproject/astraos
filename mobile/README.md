# astraOS Mobile

astraOS for phones, under construction. It has the version number of astraOS for computers and comes out with it.

| Folder | What it is |
|---|---|
| `sysboard/` | SysBoard for phones in Rust: lock, home screen, widgets, panels, search, settings. Drawn by the same engine as on the computer (`crates/gfx`, `ui`, `sysanim`). `sysboard-phone` runs it without a phone and makes pictures (`try/*.txt`). |
| `android/` | The shell around it in Kotlin: windows, notices, passcode, radio, updates. `look/` holds the values Android itself reads. |
| `rom/` | Makes the system: Google's plain Android 17 (`base.json`) without its launcher, with SysBoard. `try.sh` starts it in a pretended phone and walks through it. |
| `drivers/`, `crates/comet` | The drivers of a phone, apart from the system. One is a **comet**; `crates/comet/s24-ultra.txt` is the list of the Galaxy S24 Ultra. |
| `oneos/` | astraOS beside One UI on a Galaxy, with [OneOS](https://github.com/fahadalijaved/OneOS). Read its README before handing anything on. |

**One system for all phones.** The image has no drivers in it. What a phone needs is laid down at `/oem` by its comets, and an
update of the system (`crates/rom`) never touches that. A comet holds what we wrote (settings, permissions, values), never a
maker's closed files: those stay where they are, on the phone's own `vendor`.

**The kernel** is the phone's own (Linux, with the maker's drivers), as everywhere on Android phones: FreeTNU has no drivers for
these chips.

**Updates**: `astraOS-mobile-VERSION.astrarom` with a signed list, from the mirror first, then from the releases here. If the new
system does not start twice, the old one comes back.

**Keys**: systems built here are signed with Android's public test keys (`"keys": "test"` in `rom.json`) and are for trying out.
The workflow puts none of those into a release.
