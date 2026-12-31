package android.media.projection;
/** Names only: see build.gradle.kts. */
public interface IMediaProjectionWatcherCallback extends android.os.IInterface {
    void onStart(MediaProjectionInfo i); void onStop(MediaProjectionInfo i); void onRecordingSessionSet(MediaProjectionInfo i, android.view.ContentRecordingSession s); void onMediaProjectionEvent(MediaProjectionEvent e, MediaProjectionInfo i, android.view.ContentRecordingSession s);
    abstract class Stub extends android.os.Binder implements IMediaProjectionWatcherCallback { public android.os.IBinder asBinder() { throw new RuntimeException(); } }
}
