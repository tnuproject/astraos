//! The key by which a phone knows this computer again. It lies with the person and never leaves the computer; the phone is given
//! the open half, in the form that Android's own lock keeps numbers.
use crate::{e, Res};
use base64::Engine;
use rsa::{pkcs1::{DecodeRsaPrivateKey, EncodeRsaPrivateKey}, pkcs8::LineEnding, traits::PublicKeyParts, BigUint, Pkcs1v15Sign, RsaPrivateKey};
use std::path::{Path, PathBuf};

const WORDS: usize = 64;
/// (what stands before a sum of SHA-1 in a signature)
const SHA1: [u8; 15] = [0x30, 0x21, 0x30, 0x09, 0x06, 0x05, 0x2b, 0x0e, 0x03, 0x02, 0x1a, 0x05, 0x00, 0x04, 0x14];
struct Dice;
impl rsa::rand_core::RngCore for Dice { fn next_u32(&mut self) -> u32 { rsa::rand_core::impls::next_u32_via_fill(self) } fn next_u64(&mut self) -> u64 { rsa::rand_core::impls::next_u64_via_fill(self) } fn fill_bytes(&mut self, b: &mut [u8]) { getrandom::fill(b).expect("the system gives no random numbers") } fn try_fill_bytes(&mut self, b: &mut [u8]) -> Result<(), rsa::rand_core::Error> { self.fill_bytes(b); Ok(()) } }
impl rsa::rand_core::CryptoRng for Dice {}

pub struct Key(RsaPrivateKey);
impl Key {
    pub fn new() -> Res<Key> { RsaPrivateKey::new(&mut Dice, WORDS * 32).map(Key).map_err(e) }
    /// The one that lies there, or a new one.
    pub fn at(p: &Path) -> Res<Key> {
        if let Ok(t) = std::fs::read_to_string(p) { return RsaPrivateKey::from_pkcs1_pem(&t).map(Key).map_err(|x| format!("{}: {x}", p.display())); }
        let k = Key::new()?; if let Some(d) = p.parent() { std::fs::create_dir_all(d).map_err(e)?; } let t = k.0.to_pkcs1_pem(LineEnding::LF).map_err(e)?;
        let mut o = std::fs::OpenOptions::new(); o.write(true).create_new(true); #[cfg(unix)] { use std::os::unix::fs::OpenOptionsExt; o.mode(0o600); } use std::io::Write; o.open(p).and_then(|mut f| f.write_all(t.as_bytes())).map_err(e)?; Ok(k)
    }
    /// Where the person's lies.
    pub fn place() -> PathBuf { if let Some(p) = std::env::var_os("ASTRA_KEY") { return p.into(); } let v = |k: &str| std::env::var_os(k).map(PathBuf::from); let d = if cfg!(windows) { v("LOCALAPPDATA") } else if cfg!(target_os = "macos") { v("HOME").map(|h| h.join("Library/Application Support")) } else { v("XDG_CONFIG_HOME").or_else(|| v("HOME").map(|h| h.join(".config"))) }; d.unwrap_or_default().join("astra/phone.key") }
    /// The phone sends twenty bytes, as if they were a sum.
    pub fn sign(&self, token: &[u8]) -> Res<Vec<u8>> { self.0.sign(Pkcs1v15Sign { hash_len: Some(20), prefix: SHA1.to_vec().into() }, token).map_err(e) }
    /// The open half: how many words, -1/n mod 2^32, n, 2^4096 mod n, the exponent; then who this is.
    pub fn open(&self, who: &str) -> String {
        let n = self.0.n(); let le = |x: &BigUint| { let mut b = x.to_bytes_le(); b.resize(WORDS * 4, 0); b }; let b = le(n); let low = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        let mut inv = 1u32; for _ in 0..5 { inv = inv.wrapping_mul(2u32.wrapping_sub(low.wrapping_mul(inv))); } let rr = (BigUint::from(1u8) << (WORDS * 64)) % n;
        let mut o = (WORDS as u32).to_le_bytes().to_vec(); o.extend(inv.wrapping_neg().to_le_bytes()); o.extend(b); o.extend(le(&rr)); o.extend(65537u32.to_le_bytes()); format!("{} {who}", base64::engine::general_purpose::STANDARD.encode(o))
    }
}
#[cfg(test)]
pub(crate) mod tests { use super::*;
    /// What Android does with it: s^65537 mod n, by the numbers that came.
    pub fn checks(open: &str, token: &[u8], sig: &[u8]) -> bool {
        let b = base64::engine::general_purpose::STANDARD.decode(open.split(' ').next().unwrap()).unwrap(); assert_eq!(b.len(), 4 + 4 + 256 + 256 + 4); let n = BigUint::from_bytes_le(&b[8..264]);
        let inv = u32::from_le_bytes(b[4..8].try_into().unwrap()); assert_eq!(inv.wrapping_mul(u32::from_le_bytes(b[8..12].try_into().unwrap())), u32::MAX, "-1/n"); assert_eq!(BigUint::from_bytes_le(&b[264..520]), BigUint::from(2u8).modpow(&BigUint::from(4096u32), &n));
        let m = BigUint::from_bytes_be(sig).modpow(&BigUint::from(65537u32), &n).to_bytes_be(); let mut want = vec![1u8]; want.extend([0xff; 256 - 3 - 35]); want.push(0); want.extend(SHA1); want.extend(token); m == want
    }
    #[test] fn the_phone_can_check_it() { let k = Key::new().unwrap(); let t = [7u8; 20]; let s = k.sign(&t).unwrap(); assert!(checks(&k.open("astra"), &t, &s) && !checks(&k.open("astra"), &[8; 20], &s)); }
    #[test] fn it_stays_the_same() { let p = std::env::temp_dir().join(format!("astra-key-{}/k", std::process::id())); let a = Key::at(&p).unwrap().open("x"); assert_eq!(a, Key::at(&p).unwrap().open("x")); #[cfg(unix)] { use std::os::unix::fs::PermissionsExt; assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600); } std::fs::remove_dir_all(p.parent().unwrap()).unwrap(); }
}
