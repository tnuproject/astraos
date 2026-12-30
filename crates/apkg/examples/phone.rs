//! An app for phones, for trying out: `phone APP.APK PICTURE OUT.apkg`. Signed with a key that everybody has.
fn main() -> std::io::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect(); let [app, icon, to] = &a[..] else { panic!("phone APP.APK PICTURE OUT.apkg") };
    let m = serde_json::from_value(serde_json::json!({ "id": "orbita", "name": "Orbita", "version": "1.0", "author": "astraOS", "about": "A diary of the sky, for trying out.", "icon": "icon.png", "device": apkg::PHONE })).map_err(std::io::Error::other)?;
    apkg::pack(&m, &[(apkg::ANDROID.into(), std::fs::read(app)?), ("icon.png".into(), std::fs::read(icon)?)], &ed25519_dalek::SigningKey::from_bytes(&[7; 32]), to.as_ref())
}
