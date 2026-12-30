package android.service.trust;
/** Names only: see build.gradle.kts. */
public class TrustAgentService extends android.app.Service {
    public void onDeviceLocked() {}
    public void onDeviceUnlocked() {}
    public final void grantTrust(CharSequence message, long durationMs, int flags, Object callback) { throw new RuntimeException(); }
    public final void revokeTrust() { throw new RuntimeException(); }
    public final void setManagingTrust(boolean y) { throw new RuntimeException(); }
    @Override public final android.os.IBinder onBind(android.content.Intent i) { throw new RuntimeException(); }
}
