# astraOS on a Galaxy, beside One UI

[OneOS](https://github.com/fahadalijaved/OneOS) by Fahad Ali Javed (Apache-2.0) starts a second Android on a Galaxy with
One UI's own kernel and drivers. This folder makes astraOS one of its systems. Nothing of OneOS is kept here.

- `base.json`: which version of OneOS, and for which phones.
- `get.sh DIR`: fetches it from its own repository.
- `open.sh oneos-try.zip KEYS OUT.apk`: opens what the workflow made on the computer of its owner, and signs it with a key that
  stays the same, so that a phone takes it over the version before.
- `port.py`: puts astraOS in: its image, the files OneOS's own scripts patch, the drivers of the phone (`mobile/drivers`).
- `astraos_oem.sh`: lays those drivers at `/oem` when astraOS is started there.

`build.json` beside the result is the card that Astraify reads (`mobile/astraify`): with the opened .apk and the .img.gz in one
folder, "Open a folder…" there lays all of it on the phone over the cable. OneOS then has nothing left to pick: `port.py` lets
it take what the cable brought, and `astraos_oem.sh` takes the drivers that were chosen for just this phone.

What it needs: a phone of Samsung with One UI 9 (Android 17), root (KernelSU, or root until the next restart), and One UI's
lock screen without a code for the first try. Which phones, and what is known of them: [docs/oneos-phones.md](../../docs/oneos-phones.md).

**Not to be handed on.** Parts of OneOS's session scripts come from
[OneLineage](https://github.com/WeWaffles/OneLineage), which has no licence; its author allowed OneOS to publish them, and
says that this is not a licence for others. So what is built here is for one's own phone. The workflow `oneos` keeps its
result for the holder of one key only (`try.pem`), and there is no release of it until WeWaffles agrees.

    openssl cms -decrypt -binary -inform DER -inkey KEY -in OneOS-astraOS-V.apk.cms -out OneOS-astraOS-V.apk
