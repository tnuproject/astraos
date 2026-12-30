package it.astraos.finger;

import android.hardware.fingerprint.FingerprintManager;

/** How far the learning of a finger has come. */
class Learns extends FingerprintManager.EnrollmentCallback {
    private final Finger.Say say;
    Learns(Finger.Say s) { say = s; }
    @Override public void onEnrollmentProgress(int left) { say.left(left); }
    @Override public void onEnrollmentHelp(int code, CharSequence words) { say.help(code); }
    @Override public void onEnrollmentError(int code, CharSequence words) { say.wrong(code); }
}
