#!/bin/sh
# A small app for phones, for trying out how one is put there: app.sh OUT.apkg. Needs $ANDROID_HOME and Java.
set -e; H=$(cd "$(dirname "$0")/../.." && pwd); T=$(mktemp -d); B=$(ls -d "$ANDROID_HOME"/build-tools/* | sort -V | tail -1); J=$(ls -d "$ANDROID_HOME"/platforms/android-*/android.jar | sort -V | tail -1)
mkdir -p "$T/res/drawable"; cp "$H/assets/icons/png/weather.png" "$T/res/drawable/icon.png"
cat > "$T/AndroidManifest.xml" <<'X'
<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="it.astraos.orbita" android:versionCode="1" android:versionName="1.0">
    <uses-sdk android:minSdkVersion="34" android:targetSdkVersion="36" />
    <uses-permission android:name="android.permission.INTERNET" />
    <uses-permission android:name="android.permission.CAMERA" />
    <uses-permission android:name="android.permission.POST_NOTIFICATIONS" />
    <application android:label="Orbita" android:icon="@drawable/icon" android:hasCode="false">
        <activity android:name="android.app.Activity" android:exported="true"><intent-filter><action android:name="android.intent.action.MAIN" /><category android:name="android.intent.category.LAUNCHER" /></intent-filter></activity>
    </application>
</manifest>
X
"$B/aapt2" compile --dir "$T/res" -o "$T/res.zip"; "$B/aapt2" link -I "$J" --manifest "$T/AndroidManifest.xml" -o "$T/raw.apk" "$T/res.zip"; "$B/zipalign" -f 4 "$T/raw.apk" "$T/app.apk"
keytool -genkeypair -keystore "$T/k.jks" -storepass orbita -keypass orbita -alias k -keyalg RSA -keysize 2048 -validity 9000 -dname CN=Orbita 2>/dev/null; "$B/apksigner" sign --ks "$T/k.jks" --ks-pass pass:orbita "$T/app.apk"
# (a part of it as Google Play has them: only for the sharpness of this screen, with nothing in it)
printf '<manifest xmlns:android="http://schemas.android.com/apk/res/android" package="it.astraos.orbita" split="config.xxhdpi" android:versionCode="1"><application android:hasCode="false" /></manifest>' > "$T/part.xml"
"$B/aapt2" link -I "$J" --manifest "$T/part.xml" -o "$T/part.raw" && "$B/zipalign" -f 4 "$T/part.raw" "$1.part" && "$B/apksigner" sign --ks "$T/k.jks" --ks-pass pass:orbita --min-sdk-version 34 "$1.part"
cd "$H" && cargo run -q -p apkg --example phone -- "$T/app.apk" "$T/res/drawable/icon.png" "$1"; ls -l "$1"
