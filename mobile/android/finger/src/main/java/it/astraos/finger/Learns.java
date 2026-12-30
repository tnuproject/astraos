package it.astraos.finger;

import android.hardware.fingerprint.FingerprintManager;

/** How far the learning of a finger has come. */
public class Learns extends FingerprintManager.EnrollmentCallback {
    public interface Say { void left(int n); void help(int code); void wrong(int code); }
    private final Say say;
    public Learns(Say s) { say = s; }
    @Override public void onEnrollmentProgress(int left) { say.left(left); }
    @Override public void onEnrollmentHelp(int code, CharSequence words) { say.help(code); }
    @Override public void onEnrollmentError(int code, CharSequence words) { say.wrong(code); }
}
