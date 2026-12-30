# MeChat

Messages between people with an astraID. The app is `apps/mechat` (Lyra). What closes, opens, keeps and brings messages is `crates/link/src/chat.rs` in `astra-link`, which goes on without a window. The notices are drawn by the desktop (`sysboard/src/chat.rs`).

## Who can read what

- **Two pairs of keys for each person**, the same on all their devices: P-256 to close boxes, Ed25519 to sign. They are made from the key of the account, which the server does not have (`Ids::of`). The open halves are the card of the person, signed by itself.
- **One key for each conversation.** It comes as a box for each of its people, closed with what the two have in common (ECDH), and signed. When somebody leaves, a new one is made before the next word; those are the epochs. Who comes later gets the key of that moment and sees nothing from before.
- **Words** (`wrap`, `unwrap`) are signed by who says them and closed with AES-256-GCM. The conversation, the epoch, the person and the number of the word belong to the seal: nothing can be moved elsewhere.
- **Photos, files and voices** are closed with a key of their own, which is in the word.
- **The server** knows who is in a conversation, and when and how much is written. It does not know the words, the pictures, the reactions or the name of a group. It keeps the closed words, so that they are on all devices of a person.

## What it does not do

- There is no new key for every message ("forward secrecy"). Whoever gets hold of the key of an account can open what was written with it.
- The list of the people of a conversation comes from the server, and so do their cards the first time. A card that changes later is shown. Who wants to be sure compares the safety number in the details of a conversation.
- A word can be changed or taken back for one hour. Those who have read it have read it.

Miria sees a conversation only when she is asked there, and she runs on this computer.

## On a phone

`phone/mechat` is MeChat for Android: an app of its own, with the same engine. `phone/engine` is `crates/link/src/chat.rs` behind a small door for Kotlin (`act`, `next`), so a word is closed, signed, opened and kept by the same code as on the computer. `phone/engine.sh` builds it, `phone/mechat/pick.py` brings the letters, symbols and words of the system.

- The token and the key of the account lie in a box that only the safe of the phone (Android Keystore) can open. The conversations lie in the folder of the app, which other apps cannot read; they are left out of the backups of Android.
- A service keeps the line to our server open. There is no push service of another company, so nobody else hears that a message has come. The price: Android has to be asked to let it run when the phone rests. Without that it is stopped after a while, and messages come when it looks again, every quarter of an hour. It is no "foreground" service, which would show a notice that never goes away.
- The server takes it for an app and not for a device: nothing is sent to it with PetalDrop.
- What it does not have: Miria, and the cards of the other apps of the computer (weather, song, note). It shows them when they come.

**The messages of the phone's number** (SMS and MMS) are there too, once MeChat is the app for them: beside the others, in blue, with
a sign, because they are not closed: every network on the way can read them. They stay in the store of Android; a computer sees them
over the phone ([phone.md](phone.md)). RCS is not there: Android gives it to no app but Google's own.

There are two builds, for the reason in [phone.md](phone.md): **web**, from the site, without the rights for text messages, and
**full** (`MeChat-full-V.apk`), with them, which is in astraOS for phones and otherwise installed with a cable.

`phone/engine/examples/talk.rs` is the engine without a phone, to try things out.
