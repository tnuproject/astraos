# Apps for phones

An app for phones with astraOS is written in Lyra like one for the computer, and packed as an `.apkg` with `"device": "phone"`. Inside
is an `app.apk` that the packer makes by itself (`crates/apk`): the player (`mobile/android/player`) with the files of the app, its
name, its icon and only the rights it asks for. Nobody has to write Kotlin, and neither Gradle nor the Android SDK is needed.

    apkg check DIR                       # reads app.json and the code, says what is wrong
    apkg pack DIR -o OUT.apkg -k KEY     # ASTRA_PLAYER=player.apk says with which player

One folder can serve both. What is only for phones lies in `phone/` beside the rest and is laid over it (`mobile/apps.py`): most
apps of the system are the same file on both, with `app.phone ? … : …` where a finger needs more room than a mouse.

## What a page knows of the phone

| | |
|---|---|
| `app.phone` | true on a phone |
| `app.top`, `app.bottom` | how high the status bar and the line at the bottom are: nothing to tap goes there |
| `win.width`, `win.height` | the room there is, in points |
| `.bare(edges: true, clear: true, dark: true)` | the window reaches under both bars; `dark` makes what stands in them white |
| `pages({ back() }) { first(); if open_ != none { second() } }` | pages over each other: the last one is seen; the finger from the edge draws it away and calls the function |
| `app.back("Label") { … }` | the way back in a page of your own: the button above, and the swipe from the edge |
| `split(…)` | two columns on the computer, one after the other on a phone |
| `on news(what)` | something of the phone has changed: `"where"`, `"calls"`, `"people"`, `"vlc"` … |
| `on open(l)` | files and addresses that were opened with the app |

## What a finger does by itself

A `split` page and a window over another go back with the finger, from the left edge or from anywhere that is not pulled sideways
already, and the page before lies below meanwhile, scrolled to where it was. Pictures beside each other: `scroll(across: true, pages: WIDTH, onPage: { i in … }) { row(gap: 0) { … } }` stops at every one of them and never goes past one. A `sheet` goes down with the finger. An app says nothing
for that. These it can ask for:

| | |
| --- | --- |
| `.falls { big = false }` | a page over the whole screen that comes from below (what plays, in Music): the one behind it stays as it is, and it goes down with the finger. On a computer it comes from below and goes there again |
| `.flies(name)` | on a picture, or on any part: it is the same one as another of this name, so it flies here from there, and back when it goes (from the rows of Photos to the large one, from the small player to the large one) |
| `.swipes { answer(m) }` | it goes to the right with the finger, shows the arrow of an answer, and swings back; if it went far enough, the code runs (from 27.4 on: `try v.swipes({ … }) ?? v` also runs on an older one) |
| `.above()` | a page of your own over the whole screen, bar and all |
| `drum(60, $minute, two: true)` | rows on a drum that turns under the finger and stands still on one (a number: 0 and up to it; or a list, as for `segment`). `row: 38` says how high a row is, and five are seen |
| `.offset(x, y, held: true)` | it is at once where it is said to be, as long as a finger has it; without `held` it swings there |

```
stack { image(f.path).fill().flies(f.path) }.fill().offset(0, low, held: pulled)
    .onDrag { p in if p.end { pulled = false; if low > 110 { open = none } else { low = 0 } } else { pulled = true; low = max(0, p.dy) } }
```

**A colour of its own**: `"tint": "#25d366"` in the `app.json` of a phone is what `.accent`, its buttons and its switches are then.

## What an app may ask

`board.ask(NAME, WITH)` gives an answer or `none`; put a `try` before it, so that it also runs where there is no such thing. What
needs a right stands in `"allow"` of `app.json`; the person is asked the first time.

**While nobody looks** an app sleeps, and what has to ring at a time is told to the system beforehand (`board.due`). One that
waits for messages says so with `"stays": true` in its `app.json` and `app.stay()` in the code: then it goes on, and Android's lasting
notice about that is not shown. **Programs of its own** lie in `bin/android-aarch64/NAME` (built with the NDK, 16 KB pages) and are
started with `process.start([app.program("NAME")])`; other programs there are not.

What an app may use (`"allow"`) is asked for when it is opened first. An app that does not know yet whether it needs the camera, the
microphone or the place, like a browser, says `"asks": "late"`: then it is asked when it is wanted.

| Asked | Right | Answer |
|---|---|---|
| `"where"`, `[on: true, way: true]` | `where` | `[lat, lon, acc, head, speed, high, at]`, or `[no: "may"/"off"/"yet"]`; with `on` it goes on listening and tells `news("where")` |
| `"place"` | `place` | the town, roughly |
| `"sense"`, `[lat:, lon:]` | – | `[north, deg, x, y, tilt, flat, sure]`: where the phone points and how it lies; with a place the north of the maps |
| `"buzz"`, `"medium"` | – | a small knock under the finger: `"select"` (something passes by), `"soft"` (something lands), `"light"`, `"medium"`, `"rigid"` (it goes no further), `"heavy"` (it was held), `"success"`, `"warning"`, `"error"`. Buttons, switches, wheels, sliders and what is held knock by themselves; `.feels("medium")` says it of a view that is to be felt as soon as it is touched |
| `"reads"`, `path` | – | the code in a picture: `"qr …"`, `"ean13 …"`, `"code128 …"`, `"code39 …"`, `"itf …"`, or `""`; a `Player` with a camera says it in `player.code` (squares) and `player.bars` |
| `"bright"`, `true` | – | the screen as bright as it can be, until `false` |
| `"people"`, `"people.keep"` | `people` | the contacts, and writing them |
| `"days"`, `"days.keep"` | `days` | the calendar, and writing it |
| `"calls"`, `"near"` | `calls` | the calls that were, and the one that is on |
| `"me"` | – | who is signed in with an astraID ([astraid.md](astraid.md)) |
| `"screen"`, `[side: "wide"/"high"/"", bare: true]` | – | the page lies on its side, or fills the whole screen without the bars |
| `"share"`, `[paths]` | – | the sheet for sharing |
| `"open"`, `path` | – | opened by the app for it |
| `"give"`, `[paths]` | – | gives back what another app wanted to have chosen (`"opens": ["choose"]`) |
| `"picture"`, `[path, to, at, wide]` | – | a small picture of a film or a photo |
| `"m4a"`, `[path:, to:]` | – | what was spoken into `sound.record`, made small to be sent: AAC in an `.m4a`, or Opus in an `.ogg` when `to` ends so |
| `"sound"`, `true` | – | an app whose own program makes the sound says that it wants to be heard; `on news` then hears `sound:off` (a call), `sound:on` (it may go on) and `sound:stop` (another player, headphones pulled out) |
| `"about"`, `path` | – | what a file with sound or pictures is |
| `"pdf"`, `"pdf.page"` | – | the pages of a PDF, one as a picture |
| `"zip"`, `"unzip"`, `"book"` | – | packing, unpacking, the parts of an EPUB |
| `"web"`, `"web.shot"` | `network` | what goes on in a `web(…)` view |
| `"wifi"`, `[name:, word:, kind:]` | – | the phone asks whether this network is to be joined, and joins it (what a code on a router says) |
| `"over"` | – | opened from the lock screen: may it stay above it? Only what was made since then is shown there |
| `"cameras"` | `camera` | what cameras there are |
| `"sound"`, `"zones"`, `"offset"` | – | how loud it is, the time zones, the distance to UTC in minutes |

`"mind"` is Miria. She answers only apps of the system: what she is told stays on the phone.

`app.open(ADDRESS)` leads to the app for it: `geo:` to Maps, `tel:` to Phone, `mailto:` to Mail, `https:` to Planet.

**Somebody who is signed in on a site.** `"accounts": ["tiktok.com"]` names the sites on which an app does something for the person.
They sign in on the page of the site itself (`board.ask("web", [do: "new", …])`, as in `mobile/clients/site`); then
`board.ask("web.call", [id: TAB, file: "page.js", with: […], wait: 25])` runs the body of an async function in that page, with what was
given along as `q`, and brings back what it returns. It asks the site as the page's own buttons do. On any other page it says no.
What the page tells without being asked (`astra.postMessage('{"…":…}')`) comes to `on news(what)` as `page:{…}`. `[do: "give", files: […]]`
hands files to the next field for files on the page. `[do: "lend", key: KEY, file: PATH]` lets
`page.js` read one file, once, at `/.astra/KEY` of the site, to send it there. `http.get` also says which `cookies` came and at which `url` it ended. A page that is opened with
`sound: true` may play without having been touched: for a player that is steered from elsewhere.

A file `start.js` beside `page.js` is run at the very beginning of every page of those sites, before their own scripts. It is for
services whose page signs what it asks for: there one listens to what the page is answered instead of asking oneself.

`board.ask("keep", [path, folder])` puts a film, a photo or a song of the app among those of the phone; it needs no permission.

**A film of one's own** (only with `"player": "stream"`). `board.ask("film.make", [parts: [[path:, from:, to:, photo:]], speed:, tint: [16 numbers],
over: [[text:, x:, y:, size:, color:, back:, turn:]], song:, songFrom:, loud:, songLoud:, wide: 1080, high: 1920, to: PATH])` makes one film out of
several; what lies over it may also be a line of the finger: `[line: [[x, y], …], size:, color:]`. `[do: "photo", path:, tint:, over:, wide:, high:, turned:, to:]`
does the same with one photo, which stays a photo. `[do: "far"]` says how far it is in percent, `[do: "stop"]` ends it. `player.set("tint", [16 numbers])` shows the same colours while a film
plays. `board.ask("may", ["camera", "microphone"])` asks for what the app needs only now (`"asks": "late"`). A `Player(picture: "live:eye")`
shows a camera there, too.

**Links to a site.** `"links": ["tiktok.com", "discord.com/channels"]` in the `app.json` says for which sites an app is there
(twelve at most; `tiktok.com` means `vm.tiktok.com` too). A link to one of them, tapped in any other app, in a notice or on a page in
Planet, then opens in it, and comes as an address to `on open(l)`. What an app does not understand it hands on to the browser with
`board.launch("browser", [address])`, which never comes back to it.

## What an app opens

Each ending in `"opens"` becomes a door that other apps see, Android's as well:

| `"opens"` | What arrives in `on open(l)` |
|---|---|
| endings of files (`mp4`, `pdf`, `epub`, …) | the path |
| `mailto`, `url`, `tel`, `geo` | the address |
| `vcf` | the file, or `new?name=…&phone=…&mail=…&company=…&note=…&address=…`: a contact to be written down |
| `ics` | the file, or `new?title=…&place=…&note=…&from=…&to=…&all=…` (times in milliseconds): an event |
| `alarm` | `alarm:7:30:Label`, `set:7:30:Label` (without a question), `timer:SECONDS`, `alarms`, `timers` |
| `camera` | `photo`, `film`; `wants:photo` when another app waits for it |
| `choose` | `wants:…`: another app waits for files, see `"give"` |

## The apps of the system

`mobile/apps.py OUT KEY PLAYER.apk [NAMES]` packs them: those of the computer (`apps/`) that make sense on a phone, and those that
only a phone has (`mobile/apps/`: Maps, Books, Podcasts, Translate, Compass, Cards, Steps, Magnifier, Tips). Without a list it packs all. The thin player has neither
letters nor the engine in it, since they lie in the system once for all (`/system_ext/etc/astra`): an app of the system is a few
hundred kilobytes. What is handed on outside of astraOS needs the whole player.

`mobile/clients/site` is what the clients share that show the site of a service (`mobile/clients/list.txt`): a page in our own
frame with the way back, the accounts, downloads, sharing and pictures from our own apps. `"player": "vlc"` in the `phone/app.json`
of an app takes the player with libVLC in it (LGPL-2.1-or-later), as VLC does. The games and small tools of `store/` run on both and are packed
in the same way (`mobile/apps.py … store/sudoku`).

## Trying it

    ASTRA_STAGE=1 ASTRA_SCRIPT=steps.txt ASTRA_OUT=pictures astra-code DIR

shows a phone without one and follows `steps.txt` (`wait 1`, `click X Y`, `type …`, `shot NAME`, `quit`). What asks the phone
gets `none` there. `mobile/rom/try.sh` starts the whole system in a pretended phone and walks through every app.
