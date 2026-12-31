package android.hardware.input;
/** Names only: see build.gradle.kts. */
public interface IKeyGestureEventListener extends android.os.IInterface {
    void onKeyGestureEvent(AidlKeyGestureEvent event);
    abstract class Stub extends android.os.Binder implements IKeyGestureEventListener { public android.os.IBinder asBinder() { throw new RuntimeException(); } }
}
