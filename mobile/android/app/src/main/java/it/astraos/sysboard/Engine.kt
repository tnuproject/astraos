package it.astraos.sysboard

import android.view.Surface

/** What is written in Rust. All of it is called on the one thread that draws (`Shell.board`). */
object Engine {
    init { System.loadLibrary("sysboard") }
    /** The card's name comes back, or nothing if there is none. */
    external fun begin(assets: String, lang: String, w: Int, h: Int, scale: Float, layout: String): String?
    /** 0: the large window, 1: the status bar, 2: the line at the lower edge, 3: the keyboard. */
    external fun surface(which: Int, s: Surface?)
    external fun tell(what: String, json: String)
    external fun picture(name: String, dots: IntArray, w: Int, h: Int)
    /** A picture that is on the card already. */
    external fun buffer(name: String, b: android.hardware.HardwareBuffer)
    external fun touch(kind: Int, x: Float, y: Float)
    external fun button(which: Int, down: Boolean)
    external fun key(name: String, words: String)
    /** 1: more is to come, 2: the large window is not needed now, 4: words are being written, 8: it takes the finger only where `spots` says. */
    external fun frame(seconds: Float, /** how long it had rested before */ rest: Float): Int
    /** In how many thousandths of a second it wants to be asked again, although nothing moves; 0: not at all. */
    external fun soon(): Int
    /** What keeps it from resting. */
    external fun why(): String
    /** Draws what `frame` has moved. Before it, `glass` says where the system has to blur what an app shows: eleven numbers for each place. */
    external fun paint()
    /** One panel that was not seen yet is made ready, while nothing moves. true: there are more. */
    external fun ahead(): Boolean
    external fun glass(): FloatArray?
    external fun spots(): IntArray?
    external fun next(): String?
    /** The keyboard: what is written in, which finger is where, and how high it is on a screen of this width. */
    external fun keys(what: String, json: String)
    /** Words into another language, on any thread: see MindDoor. */
    external fun turn(what: String, json: String): String?
    external fun keysTouch(kind: Int, id: Int, x: Float, y: Float)
    external fun keysHigh(w: Int): Int
}
