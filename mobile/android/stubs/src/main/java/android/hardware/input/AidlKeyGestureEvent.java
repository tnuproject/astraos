package android.hardware.input;
/** Names only: see build.gradle.kts. */
public class AidlKeyGestureEvent implements android.os.Parcelable {
    public int gestureType; public int action; public int flags;
    @Override public int describeContents() { throw new RuntimeException(); }
    @Override public void writeToParcel(android.os.Parcel p, int f) { throw new RuntimeException(); }
}
