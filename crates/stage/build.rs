// On Windows a program carries its icon and its name in itself. STAGE_APP=astraify: those of Astraify.
fn main() {
    println!("cargo:rerun-if-changed=icon.ico"); println!("cargo:rerun-if-changed=../../mobile/astraify/icon.ico"); println!("cargo:rerun-if-changed=build.rs"); println!("cargo:rerun-if-env-changed=STAGE_APP");
    #[cfg(windows)] if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|s| s == "windows") { let a = std::env::var("STAGE_APP").is_ok_and(|a| a == "astraify"); let n = if a { "Astraify" } else { "Astra Code" }; let mut r = winresource::WindowsResource::new(); r.set_icon(if a { "../../mobile/astraify/icon.ico" } else { "icon.ico" }).set("ProductName", n).set("FileDescription", n).set("CompanyName", "astraOS").set("LegalCopyright", include_str!("../../assets/rights.txt").trim()); r.compile().expect("the icon"); }
}
