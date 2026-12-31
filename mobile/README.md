# astraOS Mobile

astraOS for phones, under construction. It has the version number of astraOS for computers and comes out with it.

| Folder | What it is |
|---|---|
| `sysboard/` | SysBoard for phones in Rust: lock, home screen, widgets, panels, search, settings. Drawn by the same engine as on the computer (`crates/gfx`, `ui`, `sysanim`). `sysboard-phone` runs it without a phone and makes pictures (`try/*.txt`). |
| `android/` | The shell around it in Kotlin: windows, notices, passcode, radio, updates. `look/` holds the values Android itself reads. |
| `rom/` | Makes the system: Google's plain Android 17 (`base.json`) without its launcher, with SysBoard. `try.sh` starts it in a pretended phone and walks through it. |
| `drivers/`, `crates/drivers` | The drivers of a phone, apart from the system, each under the name of the part it is for; `crates/drivers/s24-ultra.txt` is the list of the Galaxy S24 Ultra. |
| `oneos/` | astraOS beside One UI on a Galaxy, with [OneOS](https://github.com/fahadalijaved/OneOS). Read its README before handing anything on. |
| `astraify/`, `crates/bridge` | **Astraify**, the program on the computer (Windows, macOS, Linux, astraOS) that puts astraOS on a phone. The window is written in Lyra, the work is done by `astra`, which speaks to the phone over the cable. |

**One system for all phones.** The image has no drivers in it. What a phone needs is laid down at `/oem` by its drivers, and an
update of the system (`crates/rom`) never touches that. A driver holds what we wrote (settings, permissions, values), never a
maker's closed files: those stay where they are, on the phone's own `vendor`.

**The apps** are `.apkg` for phones, written in Lyra: those of the computer that make sense on a phone (`apps/`), those that only a
phone has (`mobile/apps/`: Maps, Books, Podcasts, Translate, Cards, Steps, Magnifier, Compass, Tips) and the clients of the Market (`mobile/clients`). `apps.py` packs them;
[docs/phone-apps.md](../docs/phone-apps.md) says how to write one. An astraID that is signed in on the phone serves all of them
([docs/astraid.md](../docs/astraid.md)).

**Nothing of Android is to be seen**: its launcher, its files, its pickers, its sheets, its keyboard, its settings and its sounds are
not in the image, or are never opened. What another app asks Android for comes from ours: `Door`, `Choose`, `Share`, `Ask…`, `Rings`,
`Shot`, `Reel`, `Keys` in `android/app`. What is still Android's own and only has our colours: the sheet for the finger, the one for
passkeys, and printing.

**What the phone does by itself** each has a file of its own in `android/app`: the clock while it rests (`Doze`), the one for the bedside
at the charger (`Stand`, drawn by the app Clock), Focus every night (`Night`), steps (`Steps`), what helpers may read on the lock
(`Aid`), passwords (`Vault`). Who may not call is on Android's own list, which calls and SMS both ask; who is not known does not ring
if the person wants it so (`Sieve` in `android/player`, for the app Phone).

**Root is off** and no app can ask for it. Only `astra root on` turns it on, on a computer with the cable, while the maker's own system
is running and its root app allows it; it holds from the next start of astraOS until `astra root off`.

**The kernel** is the phone's own (Linux, with the maker's drivers), as everywhere on Android phones: FreeTNU has no drivers for
these chips.

**Astraify** looks at the phone, takes the drivers it needs and lays down the version that was chosen. For now it knows one way:
beside One UI, with OneOS. `tools/code.py astraify SYSTEM OUT ENGINE DRIVERS` packs it; `.github/workflows/astraify.yml` does so for
every system and walks through it with a pretended phone. It has not met a real phone yet.

**The Market** (`sysboard/src/shop.rs`, `Shop.kt`) puts the apps made for astraOS (`.apkg`) in front. Behind them are the apps of
Google Play and the free ones of F-Droid. Google Play is asked by the phone itself, without an account and without any server in
between, with [gplayapi](https://gitlab.com/AuroraOSS/gplayapi) of the Aurora project (GPL-3.0-or-later); see `Play.kt`. This is no
interface that Google offers to others: it can stop working any day, and Google's terms do not allow for it. What costs money cannot
be fetched, and nothing pretends to be a certified phone. Every file has to have the sum that was told before, and a part of the
system is never replaced from there.

**Who has which phone** and what works on it: [astraos.it/phones](https://astraos.it/phones), told by the people who use it.

**Updates**: `astraOS-mobile-VERSION.astrarom` with a signed list, from the mirror first, then from the releases here. If the new
system does not start twice, the old one comes back.

**Keys**: systems built here are signed with Android's public test keys (`"keys": "test"` in `rom.json`) and are for trying out.
The workflow puts none of those into a release.
