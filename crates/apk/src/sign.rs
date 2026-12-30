//! The signature of Android (v2): a block between the files and the list of them, with the sums of all that is around it.
use p256::ecdsa::{signature::Signer, Signature, SigningKey};
use sha2::{Digest, Sha256};

/// With its length before it.
fn lp(b: &[u8]) -> Vec<u8> { let mut o = (b.len() as u32).to_le_bytes().to_vec(); o.extend(b); o }
fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> { let b = parts.concat(); let mut o = vec![tag]; match b.len() { l @ 0..=127 => o.push(l as u8), l @ 128..=255 => o.extend([0x81, l as u8]), l => o.extend([0x82, (l >> 8) as u8, l as u8]) } o.extend(b); o }
const SUM: &[u8] = &[0x30, 0x0a, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x04, 0x03, 0x02];
const KIND: &[u8] = &[0x30, 0x13, 0x06, 0x07, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x02, 0x01, 0x06, 0x08, 0x2a, 0x86, 0x48, 0xce, 0x3d, 0x03, 0x01, 0x07];

/// The key for phones, made of the key for .apkg.
fn key(seed: &[u8; 32]) -> SigningKey { for i in 0u8.. { let mut h = Sha256::new(); h.update(b"astraOS: apps for phones"); h.update([i]); h.update(seed); if let Ok(k) = SigningKey::from_slice(&h.finalize()) { return k; } } unreachable!() }
/// What the key is, and a certificate in which it says so of itself: always the same, since Android compares it.
fn paper(k: &SigningKey) -> (Vec<u8>, Vec<u8>) {
    let point = k.verifying_key().to_encoded_point(false); let mut bits = vec![0]; bits.extend(point.as_bytes()); let spki = der(0x30, &[KIND, &der(0x03, &[&bits])]); let sum = Sha256::digest(&spki); let hex: String = sum[..8].iter().map(|b| format!("{b:02x}")).collect();
    let name = der(0x30, &[&der(0x31, &[&der(0x30, &[&[0x06, 0x03, 0x55, 0x04, 0x03], &der(0x0c, &[format!("astraOS maker {hex}").as_bytes()])])])]); let mut serial = sum[..12].to_vec(); serial[0] = serial[0] & 0x7f | 0x40;
    let t = der(0x30, &[&der(0x02, &[&serial]), SUM, &name, &der(0x30, &[&der(0x17, &[b"250101000000Z"]), &der(0x18, &[b"20751231235959Z"])]), &name, &spki]); let s: Signature = k.sign(&t); let mut bits = vec![0]; bits.extend(s.to_der().as_bytes()); (der(0x30, &[&t, SUM, &der(0x03, &[&bits])]), spki)
}
fn sums(parts: [&[u8]; 3]) -> Vec<u8> { let l: Vec<Vec<u8>> = parts.iter().flat_map(|p| p.chunks(1 << 20)).map(|c| { let mut h = Sha256::new(); h.update([0xa5]); h.update((c.len() as u32).to_le_bytes()); h.update(c); h.finalize().to_vec() }).collect(); let mut h = Sha256::new(); h.update([0x5a]); h.update((l.len() as u32).to_le_bytes()); for c in l { h.update(c); } h.finalize().to_vec() }

const HOW: u32 = 0x0201; // ECDSA with SHA-256, in pieces of a megabyte
pub fn sign(body: Vec<u8>, dir: Vec<u8>, mut end: Vec<u8>, seed: &[u8; 32]) -> Result<Vec<u8>, String> {
    let k = key(seed); let (cert, spki) = paper(&k); let how = |b: &[u8]| { let mut o = HOW.to_le_bytes().to_vec(); o.extend(lp(b)); lp(&o) };
    let data = [lp(&how(&sums([&body, &dir, &end]))), lp(&lp(&cert)), lp(&[])].concat(); let s: Signature = k.sign(&data); let signer = [lp(&data), lp(&how(s.to_der().as_bytes())), lp(&spki)].concat(); let v = lp(&lp(&signer));
    let mut block = ((v.len() + 4) as u64).to_le_bytes().to_vec(); block.extend(0x7109871au32.to_le_bytes()); block.extend(v); let size = (block.len() + 24) as u64; let mut o = body; o.extend(size.to_le_bytes()); o.extend(block); o.extend(size.to_le_bytes()); o.extend(b"APK Sig Block 42");
    let at = u32::try_from(o.len()).map_err(|_| "the app is too large")?; end[16..20].copy_from_slice(&at.to_le_bytes()); o.extend(dir); o.extend(end); Ok(o)
}
