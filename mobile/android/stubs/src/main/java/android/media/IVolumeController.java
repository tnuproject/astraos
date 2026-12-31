package android.media;
/** Names only: see build.gradle.kts. */
public interface IVolumeController extends android.os.IInterface {
    void displaySafeVolumeWarning(int flags); void volumeChanged(int stream, int flags); void masterMuteChanged(int flags); void setLayoutDirection(int d); void dismiss(); void setA11yMode(int mode); void displayCsdWarning(int warning, int ms);
    abstract class Stub extends android.os.Binder implements IVolumeController { public android.os.IBinder asBinder() { throw new RuntimeException(); } }
}
