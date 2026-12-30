# astraOS on a Galaxy, beside One UI

[OneOS](https://github.com/fahadalijaved/OneOS) by Fahad Ali Javed (Apache-2.0) starts a second Android on a Galaxy with
One UI's own kernel and drivers. This folder makes astraOS one of its systems. Nothing of OneOS is kept here.

- `base.json`: which version of OneOS, and for which phones.
- `get.sh DIR`: fetches it from its own repository.
- `port.py`: puts astraOS in: its image, the files OneOS's own scripts patch, the drivers of the phone (`mobile/drivers`).
- `astraos_oem.sh`: lays those drivers at `/oem` when astraOS is started there.

What it needs: the phone's One UI on Android 17, root (KernelSU), and One UI's lock screen without a code for the first try.

**Not to be handed on.** Parts of OneOS's session scripts come from
[OneLineage](https://github.com/WeWaffles/OneLineage), which has no licence; its author allowed OneOS to publish them, and
says that this is not a licence for others. So what is built here is for one's own phone. The workflow `oneos` keeps its
result for the holder of one key only (`try.pem`), and there is no release of it until WeWaffles agrees.

    openssl cms -decrypt -binary -inform DER -inkey KEY -in OneOS-astraOS-V.apk.cms -out OneOS-astraOS-V.apk
