# The two bases

Every astraOS computer starts out on **Debian with Linux**. **FreeTNU** is an
experiment for those who choose it: in the first setup (the step before the
last) or at any time in Settings › General › Base System. Whoever chooses it gets
a whole system of FreeTNU: kernel, drivers, programs, libraries and packages.

| | Debian | FreeTNU |
|---|---|---|
| kernel and drivers | Linux, NVIDIA's own driver | FreeTNU and its drivers |
| firmware | Debian's | the same files, out of `linux-firmware` |
| programs, libraries | Debian 13 | FreeTNU's own, and packages of CachyOS and Arch Linux (`universev2`) |
| packages | `apt` | `tpkg` |
| apps, settings, files, networks, accounts | the same | the same |
| updates (`/etc/astra-update.conf`) | `linux.manifest`: packages | `freetnu.manifest`: a whole new system |

## The change

- **What is fetched.** `astraOS-V-freetnu.astraup` is the system as a compressed
  tar (`image/freetnu/build.py`, `tools/base.sh`), signed like every update.
  Debian comes back whole out of `astraOS-V.iso` (`debian.manifest`), where it is
  not on the disk any more.
- **How it is laid out.** `astra-update base freetnu` unpacks it into `/.astra-new`
  while the computer is in use, and gives it what is the person's: accounts,
  networks, the name of the computer, the language (`crates/init/src/early.rs`).
- **When it happens.** At the next start, before anything else runs, the two
  systems change places. Only names change, so it takes no time, and a power cut
  in the middle is made good at the next start (`crates/init/src/base.rs`).
- **The trial.** FreeTNU is started once, compared with what worked with Linux,
  and somebody has to say that everything looks right. Without that, or when a
  start gets stuck, the next start is Linux, and Debian takes its place again.
- **The other base** lies switched off in `/.astra-other`, and going back needs no
  download. Whoever chose "Remove" has it deleted once the new one is known to
  work; the computer then has only FreeTNU, and the version before an update as
  the second entry of the boot loader.

By hand: `astra-update base` tells how it stands, `sudo astra-update base freetnu`
and `sudo astra-update base debian` change it (`--remove`: without the old one).

Reinstalling from the stick always brings Debian: what is yours stays, a system
that lay switched off is removed, and the choice of the base begins anew.

## Packages

What somebody has added with `apt` is installed again with `tpkg`, and the other
way round. Many have other names there: `crates/init/src/twins.rs` has the table
(`python3-pip` is `python-pip`, `fd-find` is `fd`). What has no counterpart is
named in Settings *before* anything is fetched.

## Linux drivers on FreeTNU

A module of Linux (`.ko`) belongs to the exact kernel that it was built for and
calls thousands of functions inside it. FreeTNU cannot load one, and the drivers
that Debian has on a computer are not taken along. What FreeTNU has are ports:
drivers of Linux, OpenBSD and FreeBSD compiled for it (graphics, Wi-Fi, wired
networks, Bluetooth), which use the same firmware. Settings says before the change
whether a part of the computer would be without one. Each further card means
porting its driver. NVIDIA's own driver works with Debian only.

Running a small Linux beside FreeTNU that drives the cards for it would need a
hypervisor and tables for the IOMMU in FreeTNU. It has neither.

## What is not there yet

- only for Intel and AMD processors, not for 64-bit ARM;
- Mozc, which writes Japanese, and libcamera have no package for FreeTNU yet.
