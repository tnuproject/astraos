package it.astraos.finger;

/** (Whoever uses this never sees what kind Android's own class is.) */
public final class Finger {
    public interface Say { void left(int n); void help(int code); void wrong(int code); }
    public static Object learns(Say s) { return new Learns(s); }
    /** (its own class: a phone without a face sensor may not know the kind) */
    public static Object looks(Say s) { return new Looks(s); }
    private Finger() {}
}
