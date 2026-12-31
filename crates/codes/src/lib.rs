//! The codes of black and white squares that a camera sees, and those of bars ([`bars`]).

pub mod bars;

/// What the first one says that can be read; empty if there is none. `v`: how light each dot is, row by row.
#[cfg(feature = "camera")]
pub fn read(v: &[u8], w: usize, h: usize) -> String {
    if w < 32 || h < 32 || v.len() < w * h { return String::new(); }
    // (dark on light, as nearly all are; the other way round is looked at only if that finds nothing)
    for turn in [0u8, 255] { let mut p = rqrr::PreparedImage::prepare_from_greyscale(w, h, |x, y| v[y * w + x] ^ turn); for g in p.detect_grids() { if let Ok((_, s)) = g.decode() { let s = s.trim(); if !s.is_empty() { return s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\r' | '\t')).take(4000).collect(); } } } }
    String::new()
}

#[cfg(all(test, feature = "camera"))]
mod tests {
    use super::*;
    /// A code as a camera sees it: turned a little, not quite black, with noise, somewhere on a table.
    fn seen(s: &str, z: f32, turn: f32, light: (u8, u8)) -> Vec<u8> {
        let q = qrcode::QrCode::new(s).unwrap(); let n = q.width() as i32; let c = q.to_colors(); let (w, h) = (640usize, 480usize); let (sn, cs) = turn.sin_cos(); let mut r = 7u32;
        let mut v = vec![0u8; w * h]; for y in 0..h { for x in 0..w { let (dx, dy) = (x as f32 - 330.0, y as f32 - 236.0); let (a, b) = ((dx * cs + dy * sn) / z + n as f32 / 2.0, (dy * cs - dx * sn) / z + n as f32 / 2.0); let (i, j) = (a.floor() as i32, b.floor() as i32);
            let on = |q: i32| q >= 0 && q < n; let d = if on(i) && on(j) { if c[(j * n + i) as usize] == qrcode::Color::Dark { light.0 } else { light.1 } } else if i >= -4 && j >= -4 && i < n + 4 && j < n + 4 { light.1 } else { 120 };
            r = r.wrapping_mul(1664525).wrapping_add(1013904223); v[y * w + x] = (d as i32 + (r >> 28) as i32 - 8).clamp(0, 255) as u8; } } v
    }
    #[test] fn what_a_camera_sees_is_read() {
        for (s, z, turn) in [("https://astraos.it/phones", 8.0, 0.0), ("WIFI:T:WPA;S:Casa;P:una parola lunga;;", 7.0, 0.3), ("Ciao, perché no? 😀", 6.0, -1.1)] { assert_eq!(read(&seen(s, z, turn, (40, 215)), 640, 480), s); assert_eq!(read(&seen(s, z, turn, (215, 40)), 640, 480), s, "light on dark"); }
        assert_eq!(read(&vec![128; 640 * 480], 640, 480), ""); assert_eq!(read(&[0; 10], 640, 480), "");
    }
}
