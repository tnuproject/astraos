<div align="center">
<img src="assets/icons/png/logo_black.png#gh-light-mode-only" width="96" alt="">
<img src="assets/icons/png/logo_white.png#gh-dark-mode-only" width="96" alt="">

# astraOS

**A Linux distribution that is friendly, fast and open.**

[Website](https://astraos.it) · [Download](https://github.com/tnuproject/astraos/releases/latest) · [Make an app](https://developer.astraos.it) · [Discord](https://discord.astraos.it/)

[![build](https://github.com/tnuproject/astraos/actions/workflows/build.yml/badge.svg)](https://github.com/tnuproject/astraos/actions/workflows/build.yml)
[![release](https://img.shields.io/github/v/release/tnuproject/astraos?label=release)](https://github.com/tnuproject/astraos/releases/latest)
[![licence](https://img.shields.io/badge/licence-GPL--3.0--or--later-blue)](LICENSE)

<img src="docs/pictures/desktop.jpg" alt="The desktop of astraOS">
</div>

astraOS is a Linux distribution based on [Debian](https://www.debian.org) 13, with the newest kernel and graphics drivers from its backports. The desktop, the apps, the language they are written in, the init and the start of the computer are our own, written from scratch in Rust and Lyra. Programs for Linux and Windows run beside them.

Up to 27.0.9 astraOS ran on the [FreeTNU](https://github.com/tnuproject/freetnu) kernel. The update to 27.1 makes such a computer one on Linux and keeps its people, files, apps and settings. Since 27.2 the FreeTNU kernel lies beside Linux on computers with Intel and AMD processors, as an experiment: every computer runs on Debian with Linux, and the first setup and Settings › General › Base System let people choose FreeTNU instead. Whoever does tries it with the next start, and it stays if nothing is missing and they say that everything looks right; updates keep to the choice, and a start that gets stuck brings Linux back. At every start `/etc/os-release` and the page of fastfetch say which of the two runs ([other.rs](crates/init/src/other.rs), [about.rs](crates/init/src/about.rs)).

## What is in it

- **The desktop.** Drawn on the graphics card by one small program, with spring animations, a control centre, notifications, widgets, Spotlight, Mission Control, screen recording and accessibility tools.
- **Nearly thirty apps.** Browser, Mail, Calendar, Contacts, Photos, Music, Videos, Notes, Files, Preview, Camera and more.
- **Other people's programs.** Linux apps from Flathub, `.deb` and AppImage; Windows programs with Wine; games with Steam and [ProtonTNU](https://github.com/tnuproject/protontnu), which is there from the start.
- **Drivers.** The ones of Linux, for AMD, Intel and NVIDIA (nouveau) cards, are part of the system. The driver manager offers NVIDIA's own where there is one, and sets up printers and scanners.
- **Your phone.** MyAstra for Android brings notifications, calls, photos and the phone's screen to the computer. PetalDrop sends files to any device nearby.
- **MeChat.** Messages between people with an astraID, encrypted from end to end, with photos, voices, games and effects, on the computer and on Android ([how](docs/chat.md)).
- **Miria.** An assistant that listens, thinks and answers on the computer itself.
- **Safe updates.** Signed, installed in the background, with a way back to the version before.

<p align="center">
<img src="docs/pictures/settings.jpg" width="49%" alt="Settings">
<img src="docs/pictures/control.jpg" width="49%" alt="The control centre">
</p>

## Install it

You need a 64-bit PC (Intel or AMD, from about 2013 on) with 4 GB of memory, a USB stick of 8 GB and an internet connection for the setup.

1. Download the ISO from the [latest release](https://github.com/tnuproject/astraos/releases/latest): `astraOS-VERSION.iso`. (`astraOS-VERSION-aarch64.iso` is for [64-bit ARM](#on-64-bit-arm).)
2. Write it to the stick with [balenaEtcher](https://etcher.balena.io), Rufus (in DD mode) or `dd`. This erases the stick.
3. Start the computer from the stick. You can try astraOS first; **Install astraOS** puts it on the disk.

If the start says that something on the stick is damaged or cannot be read, try a USB port at the back of the computer first (USB 2.0 if there is one), without a hub, and then another stick.

astraOS can have the whole disk, or share it with Windows or another Linux: the installer makes room, and you choose the system whenever the computer starts. **Manage partitions** creates, resizes and deletes partitions by hand. Before you share a disk:

- Back up what matters to you.
- Turn off Secure Boot in the UEFI settings.
- Shut Windows down completely (hold <kbd>Shift</kbd> while you click *Shut down*).
- If Windows is encrypted with BitLocker, have the [recovery key](https://aka.ms/myrecoverykey) ready. An encrypted partition is made smaller in Windows itself, with *Shrink Volume* in Disk Management.

From then on it keeps itself up to date from the releases of this repository.

### On 64-bit ARM

`astraOS-VERSION-aarch64.iso` is a first version for ARM. It is tried in virtual machines of QEMU with UEFI, which UTM on a Mac with Apple silicon uses too. Give the machine 4 GB of memory, a disk of 30 GB, the ISO as a USB drive and `virtio-gpu-pci` as its display.

It starts on computers with UEFI. A Raspberry Pi, a laptop with Snapdragon or a phone often needs more than that. If you try astraOS on such a board, [tell us](https://github.com/tnuproject/astraos/issues) how far it gets.

Programs for Windows, Steam and NVIDIA's own driver exist only for Intel and AMD processors. Linux programs (.deb, AppImage, Flatpak) work when they are made for ARM.

## Build it

```sh
git clone https://github.com/tnuproject/astraos && cd astraos
cargo test --workspace            # on macOS add: --exclude astrad
tools/look.sh                     # pictures of the desktop and its apps, in build/look
```

The whole system is built by [GitHub Actions](.github/workflows/build.yml). [docs/building.md](docs/building.md) explains how to do the same at home.

| | |
| --- | --- |
| [`startup/`](startup) | what asks for the system when a computer with several starts |
| [`sysboard/`](sysboard) | the desktop: windows, bar, Dock, panels, lock screen, setup |
| [`crates/sysanim`](crates/sysanim) | SysAnimEngine, the springs that move everything. People know it as ASTRA Bubble Motion |
| [`crates/gfx`](crates/gfx), [`crates/ui`](crates/ui) | drawing, and the controls every window is made of |
| [`crates/lyra`](crates/lyra) | Lyra, the language of the apps |
| [`apps/`](apps), [`store/`](store) | the apps of the system, and more of ours for the Market |
| [`crates/init`](crates/init) | the first program that Linux starts: it shows the picture of the start and runs the services |
| [`astrad/`](astrad) | the service that does what needs an administrator |
| [`crates/update`](crates/update) | `astra-update`: new versions, and the way back |
| [`crates/tpkg`](crates/tpkg) | `tpkg`: the packages of [universev2](https://github.com/tnuproject/universev2), beside those of Debian |
| [`crates/link`](crates/link), [`phone/`](phone) | sync, PetalDrop, MyAstra and MeChat for Android |
| [`crates/guest`](crates/guest) | programs for Linux and Windows |
| [`crates/stage`](crates/stage) | Astra Code for macOS, Windows and Linux |
| [`image/`](image), [`tools/`](tools) | how all of it becomes a system |

The online services (astraID, the Market, the website) are run by us and are not in this repository. Everything the computer does with them is in [`crates/link`](crates/link) and [`crates/hardware`](crates/hardware).

## Take part

Ideas, faults and translations are welcome in the [issues](https://github.com/tnuproject/astraos/issues) and on [Discord](https://discord.astraos.it/). Before you send code, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

What we wrote ourselves is free software under the [GNU General Public License, version 3 or later](LICENSE): you may use, study, change and share it, and whoever gets a changed version from you gets its source code under the same terms.

The kernel is Linux (GPL-2.0), beside it lies FreeTNU (BSD-2-Clause), and the programs of Debian have their own licences: `/usr/share/doc/NAME/copyright` on every computer. We ship them as Debian builds them; their sources are at [sources.debian.org](https://sources.debian.org) and [snapshot.debian.org](https://snapshot.debian.org), and we send them to whoever asks for them in the [issues](https://github.com/tnuproject/astraos/issues).

The name astraOS and its logo are not covered by the licence. A changed version needs a name and a logo of its own.

Fonts, symbols, photographs and libraries by others keep their own licences: the texts lie beside the files in [`assets/`](assets), and the full list, with the sources, is at [astraos.it/licences](https://astraos.it/licences) and in `assets/licences.json`.
