package android.hardware.fingerprint;

/** Only the names, for the compiler: on the phone the real one is there. */
public class FingerprintManager {
    public static abstract class EnrollmentCallback {
        public void onEnrollmentError(int code, CharSequence words) {}
        public void onEnrollmentHelp(int code, CharSequence words) {}
        public void onEnrollmentProgress(int left) {}
    }
}
