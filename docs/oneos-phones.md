# astraOS beside One UI, on more phones

astraOS Mobile was made for the Galaxy S24 Ultra. This is the plan for the others, and how far it is. **Only the S24 Ultra
has ever run it.** On any other phone something may not work, or nothing: nobody can promise more before somebody tried.

## What is the same on all of them

- The system: one image, without drivers. It uses the kernel and the drivers that One UI has on that phone.
- The set of patched files that [OneOS](https://github.com/fahadalijaved/OneOS) lays over it. It depends on our image and not
  on the phone; OneOS gives the same one of its LineageOS to all phones.
- The way there and back, which is OneOS's.

## What is not

| What | Where it comes from now | Without it |
|---|---|---|
| May OneOS switch this phone at all | its list: 97 phones, 77 of them with plain Android, 67 of those do not fold | the app refuses |
| Drivers at `/oem` | chosen on the phone (`astraos_oem.sh`, `crates/drivers`) from what it is made of | Android's own values |
| The hole for the camera, the corners | described for the S24 Ultra only | full screen apps draw below the hole |
| Where the finger goes (readers below the glass) | OneOS asks the phone | the light is at the wrong place |
| How much glass the chip can draw | measured while it runs (SysBoard) | slow |
| Sound over Bluetooth, calls over 4G | OneOS's own work for each chip | as with its LineageOS |

## Steps

1. **The list.** Every phone for which OneOS has One UI 9 and plain Android, and which does not fold, may take astraOS. *Done.*
2. **Drivers that are chosen on the phone.** `probe.sh` looks at its parts (nothing of its owner), the same program as on a
   computer chooses. Parts that nobody has described get what Android has for everybody. *Done; tried with made-up phones only.*
3. **Values that One UI knows.** The hole, the corners, the rates of the screen and the steps of its light are asked of One UI
   before the switch (`cmd overlay lookup`), and laid over Android's as an overlay when astraOS starts.
4. **Reports.** Two small files (`/data/local/tmp/astraos_log`) say what went wrong, and adb can read them. Who tries it can look at
   them and send them; nothing is sent by itself. What a report shows goes into `mobile/drivers/devices/NAME.json` ("tried").
5. **Chips, in this order:** Snapdragon 8 (S23 to S26), for they are the nearest to the S24 Ultra; Exynos (S24 to S26, A3x, A5x);
   MediaTek and the small Exynos last (A0x, A1x, A2x: little memory, a slow chip for so much glass).
6. **Folding phones and tablets.** SysBoard has to know two screens, and wide ones. Not before 1 to 5 work.
7. **Phones of other makers.** OneOS cannot: it needs One UI. There astraOS would be installed as the only system, behind an
   open bootloader, and every phone needs its own work. That is another plan.

## What nobody should expect

Paying with the phone, Samsung's own apps, and apps that ask whether the phone is untouched. And a phone that is rooted may
lose what Samsung guarantees for it.
