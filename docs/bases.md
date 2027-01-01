# The two bases

Every astraOS computer starts on **Debian with Linux**. **FreeTNU** is an
experiment for those who choose it: in the first setup (the step before the
last) or at any time in Settings › General › Base System. This page says what
that means today, and what a complete FreeTNU base would need.

## Today

| | Debian | FreeTNU |
|---|---|---|
| kernel and drivers | Linux, firmware, NVIDIA's own driver | FreeTNU and its drivers (`/System/Library/Astra/freetnu`) |
| programs, libraries, packages | Debian 13 | the same ones |
| apps, settings, files | the same | the same |
| updates | `linux.manifest` | the same bundle, which carries both kernels |

- Nobody gets FreeTNU without having asked for it. The choice is kept in
  `/var/lib/astra/kernel/want`; an update does not change it.
- FreeTNU is on trial first: it is started once, compared with what worked with
  Linux, and somebody has to say that everything looks right. Without that, or
  when a start gets stuck, Linux starts (`crates/init/src/other.rs`).
- Saved Wi-Fi networks are not tied to the name of a card, which can differ
  between the two (`crates/init/src/nets.rs`, at every start).
- `/etc/os-release` (`PRETTY_NAME`, `VARIANT`, `ASTRA_BASE`) and the system-wide
  page of fastfetch are written at every start for the base that runs
  (`crates/init/src/about.rs`). `ID` and `ID_LIKE` do not change: packages are
  Debian's with both.

## Linux drivers on FreeTNU

A module of Linux (`.ko`) belongs to the exact kernel that it was built for and
calls thousands of functions inside it. FreeTNU cannot load one. What it has are
ports: drivers of Linux, OpenBSD and FreeBSD compiled for it (graphics, Wi-Fi,
wired networks). Each further card means porting its driver.

Running a small Linux beside FreeTNU that drives the cards for it would need a
hypervisor and tables for the IOMMU in FreeTNU. It has neither.

## A complete FreeTNU base

Not begun. It would replace Debian's files instead of only the kernel:

1. a root file system made of FreeTNU's packages (`universev2`) on which the
   desktop, the apps and the services of astraOS run as they do on Debian's;
2. a table from Debian's packages to FreeTNU's, for what people have installed,
   and a list of what has no counterpart, shown *before* anything is changed;
3. the move itself. The way from FreeTNU to Debian exists (`crates/move`,
   `crates/init/src/early.rs`): the new system is laid beside the old one, swapped
   in at a start, and comes back if it does not get up. The same way, turned round;
4. the old base, kept switched off or removed, as people choose;
5. a second bundle for updates, and trials of both ways between the two bases.
