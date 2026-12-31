package android.view;
/** Names only: see build.gradle.kts. */
public interface ISystemGestureExclusionListener extends android.os.IInterface {
    void onSystemGestureExclusionChanged(int display, android.graphics.Region kept, android.graphics.Region asked);
    abstract class Stub extends android.os.Binder implements ISystemGestureExclusionListener { public android.os.IBinder asBinder() { throw new RuntimeException(); } }
}
