//! The charger was plugged in: drops rise from the lower edge, where the cable is, run together into a glass of water that fills up
//! to where the battery is, and at the end all of it goes into the small battery in the status bar.
use crate::host::Sys;
use crate::pic::*;
use crate::widgets::{long, put, water};
use gfx::{black, hex, rect, white, Align, Paint, Rec, Style};
use std::f32::consts::TAU;
use tongue::t;

/// Seconds: the drops, until it stands, until it goes away, the end.
const STAND: f32 = 1.15; const GO: f32 = 2.9; pub const END: f32 = 3.5;
#[derive(Default)]
pub struct Charge { at: Option<f32>, plugged: Option<bool> }
impl Charge {
    /// Looks whether the cable is there; the first look only takes note.
    pub fn see(&mut self, on: bool) -> bool { let was = self.plugged.replace(on); if was == Some(false) && on { self.at = Some(0.0); return true; } if !on && self.at.is_some_and(|a| a < GO) { self.at = Some(GO); } false }
    pub fn on(&self) -> bool { self.at.is_some() }
    /// Touched: enough of it.
    pub fn skip(&mut self) { if let Some(a) = &mut self.at { *a = a.max(GO); } }
    pub fn tick(&mut self, dt: f32) -> bool { let Some(a) = &mut self.at else { return false }; *a += dt.min(0.05); if *a >= END { self.at = None; } true }
    pub fn draw(&self, c: &mut Rec, w: f32, h: f32, s: &Sys, now: f32) {
        let Some(a) = self.at else { return }; let full = rect(0.0, 0.0, w, h); let out = soft(ramp(a, GO, END)); let there = soft(ramp(a, 0.0, 0.3)) * (1.0 - out); veil(c, full, there, 0.62);
        let z = 208.0; let (cx, cy) = (w / 2.0, h * 0.42); let (g1, g2) = (hex(0x7df29a), hex(0x14c79a)); let quick = s.watts >= 25.0;
        // the light at the foot, out of which they come
        let foot = ramp(a, 0.0, 0.25) * (1.0 - ramp(a, STAND, STAND + 0.7)); if foot > 0.004 { let r = rect(cx - 190.0, h - 130.0, 380.0, 260.0); c.fill(r, 0.0, Paint::Oval((0.5, 0.5), (0.5, 0.5), vec![(0.0, g1.fade(0.55 * foot)), (0.5, g2.fade(0.16 * foot)), (1.0, g2.fade(0.0))])); }
        // the drops: each with its own way and time
        let n = if quick { 34 } else { 22 }; for i in 0..n { let q = |k: f32| (i as f32 * k + 0.37).fract(); let from = q(0.618) * 0.75; let k = ramp(a, from, from + 0.62 + 0.3 * q(0.414)); if k <= 0.0 || k >= 1.0 { continue; } let e = k * k * (1.6 - 0.6 * k); let r = 3.5 + 8.0 * q(0.732); let side = (q(0.271) - 0.5) * 150.0; let x = cx + side * (1.0 - e) * (0.35 + k) + (k * 5.0 + i as f32).sin() * 7.0 * (1.0 - e); let y = mix(h + 14.0, cy + z * 0.3, e); let r = r * (1.0 - 0.45 * e); c.fill(rect(x - r, y - r * 1.12, 2.0 * r, 2.24 * r), r, Paint::down(g1.fade(0.95 * ramp(k, 0.0, 0.15)), g2.fade(0.85 * ramp(k, 0.0, 0.15)))); c.fill(rect(x - r * 0.45, y - r * 0.6, r * 0.5, r * 0.5), r * 0.25, white(0.55)); }
        // the glass: it swells when they arrive, and at the end it is as small as the battery above
        let come = ramp(a, 0.35, 0.95); if come <= 0.0 { return; } let swell = sysanim::Spring::new(0.55, 0.52).step(0.0, 0.0, 1.0, (a - 0.35).max(0.0)).0; let small = mix(1.0, 0.06, out); let (tx, ty) = (w - 42.0, 22.0); c.with(|c| { let up = out * out; c.shift((tx - cx) * up, (ty - cy) * (out * (2.0 - out))); c.zoom((0.5 + 0.5 * swell) * small, cx, cy); c.fade(ramp(come, 0.0, 0.35) * (1.0 - ramp(out, 0.8, 1.0)));
            let r = rect(cx - z / 2.0, cy - z / 2.0, z, z); let glow = 0.5 + 0.5 * (now * 2.6).sin(); let q = r.inset(-54.0); c.fill(q, 0.0, Paint::Radial((0.5, 0.5), 0.5, vec![(0.0, g2.fade(0.3 + 0.1 * glow)), (0.62, g2.fade(0.2 + 0.08 * glow)), (1.0, g2.fade(0.0))])); c.fill(r, z / 2.0, black(0.5));
            let l = s.battery.clamp(0.0, 1.0) * soft(ramp(a, 0.55, 1.75)); let i = r.inset(9.0); let high = 5.0 + 9.0 * (1.0 - ramp(a, 0.6, 2.4)); c.with(|c| { c.clip_round(i, [i.w / 2.0; 4]); put(c, &water(i, l, now * 0.8 + 1.7, high), Paint::down(g1.fade(0.38), g2.fade(0.4))); put(c, &water(i, l, now, high), Paint::down(g1, g2)); }); c.ring(r, z / 2.0, 2.5, Paint::down(white(0.5), white(0.1)));
            // small ones that go on rising in the water
            for k in 0..7 { let u = (now * (0.24 + 0.05 * k as f32) + k as f32 * 0.31).fract(); let y = i.bottom() - 12.0 - u * i.h * l; if l < 0.12 { continue; } let half = (1.0 - ((y - cy) / (i.h / 2.0)).powi(2)).max(0.0).sqrt() * i.w * 0.5; let x = cx + ((k as f32 * 2.4).sin()) * half * 0.7 + (u * TAU + k as f32).sin() * 3.0; let q = 2.0 + (k % 3) as f32; c.fill(rect(x - q, y - q, 2.0 * q, 2.0 * q), q, white(0.32 * (1.0 - u) * ramp(u, 0.0, 0.1))); }
            let st = Style { digits: true, track: -0.02, lead: 1.0, ..Style::new(58.0, 600) }; let n = gfx::text(&format!("{:.0}", s.battery * 100.0 * soft(ramp(a, 0.5, 1.5))), &st, &gfx::Lay::default()); let p = gfx::text("%", &Style::new(24.0, 600), &gfx::Lay::default()); let x = cx - (n.w + p.w + 3.0) / 2.0; c.text(&n, x, cy - 29.0, white(1.0)); c.text(&p, x + n.w + 3.0, cy - 5.0, white(0.9)); c.symbol("lightning.fill", rect(cx - 13.0, cy - 68.0, 26.0, 26.0), white(0.95));
        });
        let say = ramp(a, 0.9, 1.35) * (1.0 - ramp(a, GO - 0.1, GO + 0.2)); if say > 0.004 { c.with(|c| { c.fade(say); let y = cy + z / 2.0 + 34.0 + 12.0 * (1.0 - soft(say)); word(c, &t(if s.battery > 0.995 { "Fully charged" } else if quick { "Fast charging" } else { "Charging" }), 21.0, 600, Align::Center, rect(0.0, y, w, 28.0), white(1.0)); let mut l = vec![]; if s.left > 0 && s.battery < 0.995 { l.push(format!("{} {}", long(s.left), t("to full"))); } if s.watts >= 1.0 { l.push(format!("{:.0} W", s.watts)); } word(c, &l.join("  ·  "), 14.5, 500, Align::Center, rect(0.0, y + 31.0, w, 20.0), white(0.65)); }); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn it_comes_only_when_the_cable_does() { let mut c = Charge::default(); assert!(!c.see(true)); assert!(!c.on()); assert!(!c.see(false)); assert!(c.see(true)); assert!(!c.see(true)); assert!(c.on()); let mut n = 0; while c.tick(1.0 / 60.0) { n += 1; assert!(n < 400); } assert!(!c.on()); }
    #[test] fn pulled_out_again_it_ends() { let mut c = Charge::default(); c.see(false); c.see(true); c.tick(0.1); c.see(false); let mut left = 0.0; while c.tick(0.05) { left += 0.05; } assert!(left < 0.8); }
}
