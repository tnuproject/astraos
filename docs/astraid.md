# astraID services

Who is signed in with an astraID on a phone with astraOS need not sign in once more in every app. An app asks the system; the
system asks the person, once, with a question of its own that no app can draw over; and the app gets a name. It never sees the
password, nor the account itself. MeChat, MyAstra and Market work this way, and so can yours.

For pages in the net there is "Enter with astraID": the guide on <https://developer.astraos.it> tells about it. In the browser of a
phone with astraOS nobody has to write anything there either: the system shows who is signed in, which site asks (its address too,
as our server knows it) and what it gets to know. This is about apps.

## An app in Lyra

```swift
let me = board.ask("me")                    // what may be known without a question: none if nobody has said yes yet
let me = board.ask("me", [mail: true])      // asks, if it must. An error if they say no
text(me.name)                               // me.mail too, if they have agreed to that; me.face is their picture, a file

astraButton().onTap { me = board.ask("me", [mail: true]) }      // "Continue with astraID", as it looks everywhere
```

`[client: NUMBER, proof: P, nonce: N]` gives a `code` for your own server as well: see below.

## An app for Android, in Kotlin

```kotlin
val door = Uri.parse("content://it.astraos.sysboard.id")

// what may be known without a question
val b = contentResolver.call(door, "who", null, null); val me = b?.getString("me")          // {"name": "...", "mail": "..."}
val face = b?.getByteArray("face")                                                          // their picture, a small JPEG, if they have one

// asks the person
val ear = object : ResultReceiver(Handler(Looper.getMainLooper())) {
    override fun onReceiveResult(yes: Int, b: Bundle?) {
        if (yes == 1) hello(JSONObject(b!!.getString("me")!!)) else sorry(b?.getString("wrong"))
    }
}
val p = Parcel.obtain(); ear.writeToParcel(p, 0); p.setDataPosition(0)
val out = ResultReceiver.CREATOR.createFromParcel(p); p.recycle()                // the system must know its class
contentResolver.call(door, "ask", null, Bundle().apply { putParcelable("ear", out); putBoolean("mail", true) })
```

The app has to be in front when it asks. After a "Not now" it has to wait twenty seconds before the question can be seen again.
On other systems the door is not there, and `call` gives nothing or throws: show your own way in then.

An app is known by its name and by the sum of the certificate that it is signed with. One with the same name from somebody else
gets nothing.

## With a server of your own

A name is good for a greeting. Whom you let in is for your server to decide, from a proof that it can check.

1. On <https://developer.astraos.it>, under "Sites", write down your app: its address is `app://PACKAGE/SUM`, with the SHA-256
   of its certificate in small letters (`apksigner verify --print-certs app.apk` shows it). You get a number, the `client`.
2. The app makes a random word (43 letters or more), keeps it, and asks with `client`, with `proof`, which is the SHA-256 of that
   word in base64url, and with a `nonce` from your server.
3. It gets `code` and `to` beside the name. The code is good once and for a minute. Your server, or the app, turns it into tokens at
   `https://id.astraos.it/api/enter/token` as with any OpenID Connect provider: `grant_type=authorization_code`, `code`,
   `client_id`, `redirect_uri` (what stood in `to`) and `code_verifier` (the word).
4. Check the `id_token`: a JWT signed with ES256, with the keys at `https://id.astraos.it/api/enter/keys`.

People see in Settings, under their name, which apps and sites they have let in, and can end it there. From then on the app gets no more
news of them.

## The Google account

An astraID can have a Google account beside it (Settings, under the name). It is what Market fetches Android apps with, also those
that were bought. The account itself, with all that opens it, stays on the phone, in a store that the chip of the phone locks. What
goes to the server of astraOS is only its address, so that other devices with the same astraID can say which account to sign in
with; each of them asks Google itself. No app gets anything of it.
