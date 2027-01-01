# The phone and the computer

MyAstra (`phone/`) on the phone and `astra-link` (`crates/link/src/phone.rs`) on
the computer. Both are signed in with the same astraID; nothing else is needed.

## The line

Both are on `/api/live`, the line of a person's own devices. What they say is
closed with a key that the server does not have:

    K  = HKDF-SHA256(the account's key, "astra phone")
    {"to": ID, "t": "phone", "v": box}      box = nonce(12) + AES-256-GCM(K, JSON)
    label = "phone " + ID of the sender + " " + ID of the receiver

Each JSON has `at` (milliseconds) and `n` (random). What is older than five
minutes, or has an `n` that was there already, is not believed: a server cannot
say "answer the call" a second time.

## From the phone

| `do` | |
|---|---|
| `hi` | `{name, model, battery, charging, net, can: [...], silent}`: when a computer appears, and when something changes. `can`: notes, calls, photos, screen, touch, contacts, sound, hand |
| `note` | a notification: `{key, pkg, app, title, text, sub, time, silent, clear, call, acts: [{title, reply}], pic}` |
| `notes` | `{all: [...]}`: all that are there now |
| `unnote` | `{key}`: it is gone |
| `icon` | `{pkg, png, full}`: the app's own icon, base64; `full`: it reaches to the edges and has no shape yet |
| `call` | `{state: ring, active or idle, out, number, name, face, since}` |
| `photos` | `{re, list: [{id, name, time, size, kind, album}], more}` |
| `calls` | `{re, list: [{number, name, at, secs, how}]}`: who called and who was called, the newest first; `how`: in, out, missed, no (declined) |
| `stream` | `{re, x, what, size, addrs, port, …}`: bytes are ready, see below |
| `no` | `{re, why}`: it cannot be done; `why` is for people |

## From the computer

`look` (says `hi` and `notes`), `icons {pkgs}`, `dismiss {key}`, `act {key, i, text}`,
`answer`, `decline`, `hangup`, `mute {on}`, `dial {number}`, `calls {most}`, `ring` and `quiet` (where is
my phone?), `photos {since, after}`, `photo {id, small}`, `screen {most, fps, sound}`, `sound {}`,
`touch {k, x, y, x2, y2, ms}` (`tap`, `hold`, `swipe`), `key {k}` (`back`, `home`, `recents`, `notes`, `lock`),
`type {text}`, `clip {text}`, `far {x}`, `got {x, sum}`, `stop {x}`,
`sms {what, with}` (the messages of the phone's number, in the words of MeChat's engine: `state`, `talk`, `say`, …) and
`smsfile {id, i}` (a picture out of one: a stream).
What wants an answer has a number `re`, which the answer carries.

**The pictures of the computer** go the other way, to a phone with astraOS. The
computer says `pics {}` when it is there and when something is new; the phone asks
`pics {ask, skip}` and gets `pics {ans, list: [{id, path, time, size, kind}], more}`,
the newest first. `pic {ask, id}` is answered with `pic {ans, x, size, addrs, port}`,
a stream as below with the parts exchanged: the computer listens, the phone comes.
Instead of either, `{ans, why}` says no. `id` is the name that the picture has in the
account's space (`crates/link/src/photos.rs`), so what came from there is not
fetched twice.

## Streams

Photos, and the picture of the screen. Named `x` (8 bytes, hex), with a key of
its own: `HKDF(K, "stream " + x)`.

    frame = f (u32) + i (u64) + AES-256-GCM(key, nonce = f + i, label "stream", bytes)

Numbers are big endian. `f` says what it is: 0 the thing itself, 1 how the film
is made (SPS and PPS), 2 a picture of the film, 3 one that needs no other,
4 the size `{w, h, turn}`, 9 the end. `i` counts up over all of them.

**Directly.** The phone listens on `port`; the computer connects to all of `addrs`
at once and sends `x` (8 bytes) and HMAC-SHA256(key, "here") (32 bytes) on each.
The phone takes one of these lines and closes the others, so the computer goes on
with the one on which it hears something. Then frames come, each after its length
(u32). A photo that was cut is asked for again, three times at once and then the
next times that photos are fetched; the others do not wait for it.

**Over the server**, if that does not work within 1.5 seconds: the computer says `far`,
and frames come as bytes on the line: 16 bytes with the ID, `x`, then the
frame. Pieces have at most 256 KiB, and there are never more than 1 MiB (of the
screen: 1 MiB, older pictures are left out) that were not confirmed with `got`.

## PetalDrop

As in [petal.md](petal.md), on both lines: `/api/petal` for everybody around,
`/api/live` for one's own devices (there the key is the one the device gave
when it signed in).

## Two of them

Google Play Protect blocks an app that comes from a browser, a chat or a file
manager if its manifest has a notification listener, an accessibility service,
READ_SMS or RECEIVE_SMS, whatever it does with them
(https://developers.google.com/android/play-protect/warning-dev-guidance). So
there are two builds of the same app, with the same name and key:

- **web** (`MyAstra-V.apk`, `android` on the server): from the site. Without the
  notifications of the phone, and without mouse and keys on its screen. It says `can`
  without `notes` and `touch`, so the computer does not offer them.
- **full** (`MyAstra-full-V.apk`, `android-full`): with both. It is installed with
  `adb` from a computer; put over the other one, it keeps what is there.

The web one never loads the full one by itself: that would be going around the
protection of somebody's phone. `tools/phone.py` does not sign a web build that
has one of the four.

## Text messages

The SMS and MMS of the phone are in MeChat there (`phone/mechat/.../Sms.kt`), as long as it is the app for them. MyAstra has no
right to read them and asks for none: it asks MeChat at its door (`Door.kt`, a ContentProvider), which opens only for our own
apps with our own signature. When one comes, MeChat knocks at MyAstra with nothing but its number, and MyAstra tells the computer.
It says `can: sms` only while its switch "Text messages" is on. On the computer `crates/link/src/texts.rs` puts them beside the
other conversations; nothing of them is kept there, only pictures that were looked at, in the cache.

## The sound of the phone

`sound {}` opens a stream without pictures, `screen {sound: true}` puts the sound
into the stream of the screen. Frames of kind 5 are pieces of 20 ms: 48000 a
second, two channels, 16 bits, little endian. Silence is not sent; one piece every
five seconds says that the phone is still there. Android asks each time, and asks
once whether MyAstra may "record audio": it takes what other apps play, never the
microphone. An app may forbid it (some with bought films and music do), and then
nothing is heard of that app. The phone goes on playing by itself.

## The phone as mouse and keyboard

`hand {on: true}` from the phone: it wants to. The computer shows a question; with a
yes it opens a stream `hand` at the phone, with a no it says `hand {on: false, why}`
(`no`, `locked`, `stop`). Frames of kind 6 are lists (JSON) of what the hand did:

| | |
|---|---|
| `["m", dx, dy]` | the pointer moves |
| `["b", 0, true]` | a button goes down or up (0 left, 1 right, 2 middle) |
| `["w", dx, dy]`, `["W"]` | the page follows two fingers; they were lifted |
| `["k", "enter", "ctrl+shift"]` | a key, with others held |
| `["t", "text"]` | what was written |

A computer that is locked is never moved from outside: it says no, and being locked
ends it. There is no key for turning the computer off. "Without asking each time" is
a setting of that computer alone; it does not go over to the others.
