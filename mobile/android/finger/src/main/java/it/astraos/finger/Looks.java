package it.astraos.finger;

import android.hardware.face.FaceManager;

/** How far the learning of a face has come. */
class Looks extends FaceManager.EnrollmentCallback {
    private final Finger.Say say;
    Looks(Finger.Say s) { say = s; }
    @Override public void onEnrollmentProgress(int left) { say.left(left); }
    @Override public void onEnrollmentHelp(int code, CharSequence words) { say.help(code); }
    @Override public void onEnrollmentError(int code, CharSequence words) { say.wrong(code); }
}
