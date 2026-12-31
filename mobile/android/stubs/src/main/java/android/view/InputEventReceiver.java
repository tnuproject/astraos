package android.view;
/** Names only: see build.gradle.kts. */
public abstract class InputEventReceiver {
    public InputEventReceiver(InputChannel c, android.os.Looper l) { throw new RuntimeException(); }
    public void onInputEvent(InputEvent e) {}
    public final void finishInputEvent(InputEvent e, boolean handled) { throw new RuntimeException(); }
}
