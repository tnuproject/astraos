//! Light and dark, and the colour the user has chosen.
use crate::view::*;
use gfx::{black, hex, white, Color, Look, Paint};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Theme { pub dark: bool, pub accent: Color, /// less glass, for eyes that want calm
    pub solid: bool, /// the colours of windows and apps, softer than those of the desktop itself (`Ui::round`)
    pub quiet: bool, /// a page of a phone: a black ground, in the light of the colour of its app, and cards of glass on it
    pub phone: Option<Color> }
impl Default for Theme { fn default() -> Self { Theme { dark: true, accent: hex(0xff0084), solid: false, quiet: false, phone: None } } }

impl Theme {
    pub fn tone(&self, t: Tone) -> Color {
        use Tone::*; let d = self.dark; let p = |a: u32, b: u32| hex(if d { b } else { a });
        if self.phone.is_some() { /* (flat and neutral: colour is left to what means something) */ let g = hex(0x767680); if let Some(c) = match (t, d) { (Window, true) => Some(black(1.0)), (Window, _) => Some(hex(0xf2f2f7)), (Card, true) => Some(hex(0x1c1c1e)), (Card, _) => Some(white(1.0)), (Field, true) => Some(g.with_a(0.24)), (Field, _) => Some(g.with_a(0.12)), (Line, true) => Some(hex(0x54545a).with_a(0.55)), (Line, _) => Some(hex(0x3c3c43).with_a(0.16)), (Press, true) => Some(g.with_a(0.36)), (Press, _) => Some(g.with_a(0.20)), (Hover, true) => Some(white(0.09)), (Panel, true) => Some(hex(0x1c1c1e).with_a(0.84)), (Panel, _) => Some(hex(0xf9f9fb).with_a(0.88)), (Menu, true) => Some(hex(0x252527).with_a(0.80)), (Menu, _) => Some(hex(0xf9f9fb).with_a(0.88)), (Text, true) => Some(white(1.0)), (Text, _) => Some(black(1.0)), (Text2, true) => Some(hex(0xebebf5).with_a(0.60)), (Text2, _) => Some(hex(0x3c3c43).with_a(0.60)), (Text3, true) => Some(hex(0xebebf5).with_a(0.30)), (Text3, _) => Some(hex(0x3c3c43).with_a(0.30)), (Red | Alarm, true) => Some(hex(0xff453a)), (Alarm, _) => Some(hex(0xe5281e)), (Green, true) => Some(hex(0x30d158)), (Green, _) => Some(hex(0x34c759)), _ => None } { return c; } }
        match t {
            Text => if d { white(0.96) } else { hex(0x17161a).with_a(0.96) }, Text2 => if d { white(0.62) } else { hex(0x1c1b22).with_a(0.62) }, Text3 => if d { white(0.36) } else { hex(0x1c1b22).with_a(0.38) },
            Accent => self.calm(), Bright => self.accent, OnAccent => self.accent.ink(),
            Window => if self.quiet { p(0xf7f7f8, 0x1b1b1e) } else { p(0xf6f5f8, 0x18171c) }, Side => if self.quiet { if d { white(0.028) } else { black(0.026) } } else { self.side() }, Card => match (d, self.quiet) { (true, true) => white(0.045), (true, _) => white(0.058), (_, true) => white(0.95), _ => white(0.92) }, Field => if d { white(0.085) } else { black(0.055) },
            Line => if d { white(0.095) } else { black(0.085) }, Hover => if d { white(0.075) } else { black(0.05) }, Press => if d { white(0.14) } else { black(0.10) },
            Panel => if d { hex(0x24222b).with_a(0.58) } else { hex(0xfbfafd).with_a(0.74) }, Menu => if d { hex(0x2a2831).with_a(0.72) } else { hex(0xfbfafd).with_a(0.86) },
            Red => p(0xff3b30, 0xff453a), Alarm => p(0xc9001a, 0xff7a72), Orange => p(0xff9500, 0xff9f0a), Yellow => p(0xf5b800, 0xffd60a), Green => p(0x2fc152, 0x32d74b), Mint => p(0x00c7be, 0x66d4cf), Cyan => p(0x32ade6, 0x64d2ff), Blue => p(0x007aff, 0x0a84ff), Indigo => p(0x5856d6, 0x6e6cf5), Purple => p(0xaf52de, 0xbf5af2), Pink => p(0xff2d78, 0xff3b86), Brown => p(0xa2845e, 0xac8e68), Gray => p(0x8e8e93, 0x98989d),
            White => white(1.0), Black => black(1.0),
        }
    }
    /// The glass at the side of a window.
    fn side(&self) -> Color { if self.dark { hex(0x1f1d26).with_a(0.62) } else { hex(0xf5f3f9).with_a(0.80) } }
    /// The chosen colour without its neon edge, for what is chosen, words and small signs in windows. Buttons and switches have it as it is (`Tone::Bright`).
    pub fn calm(&self) -> Color { if !self.quiet || self.phone.is_some() { return self.accent; } self.accent.mix(black(1.0), 0.06).mix(hex(0x808080), 0.07) }
    pub fn col(&self, c: Col) -> Color { match c { Col::C(c) => Color(c), Col::T(t, a) => self.tone(t).fade(a) } }
    pub fn fill(&self, f: &Fill) -> Paint {
        let s = |v: &Vec<(f32, Col)>| v.iter().map(|(t, c)| (*t, self.col(*c))).collect();
        match f {
            Fill::One(c) => Paint::One(self.col(*c)), Fill::Down(a, b) => Paint::down(self.col(*a), self.col(*b)), Fill::Slant(a, b) => Paint::slant(self.col(*a), self.col(*b)),
            Fill::Linear(p, v) => Paint::Linear((p[0], p[1]), (p[2], p[3]), s(v)), Fill::Radial(p, v) => Paint::Radial((p[0], p[1]), p[2], s(v)), Fill::Conic(p, v) => Paint::Conic((p[0], p[1]), p[2], s(v)),
        }
    }
    pub fn look(&self, g: Glass) -> Look {
        let t = |t: Tone| if self.solid { self.tone(t).with_a(0.96) } else { self.tone(t) };
        match g {
            Glass::Side => Look { blur: 34.0, sat: 1.7, gain: 1.0, tint: if self.solid { self.side().with_a(0.96) } else { self.side() } }, Glass::Panel => Look { blur: 34.0, sat: 1.8, gain: 1.0, tint: t(Tone::Panel) }, 
            // (menus, the dock and the panels of the bar are all of the one glass of the notification centre)
            Glass::Menu => self.look(Glass::Panel),
            Glass::Bar => Look { blur: 26.0, sat: 1.7, gain: 1.0, tint: t(Tone::Panel).with_a(if self.solid { 0.96 } else if self.dark { 0.38 } else { 0.42 }) }, Glass::Thin => Look { blur: 22.0, sat: 1.6, gain: 1.06, tint: if self.dark { white(0.12) } else { white(0.34) } },
            Glass::Inner => Look { blur: 18.0, sat: 1.6, gain: 1.0, tint: t(Tone::Window).with_a(0.72) },
        }
    }
    /// The light along the edge of glass: it falls from above.
    pub fn rim(&self) -> Paint { if self.dark { Paint::Linear((0.0, 0.0), (0.0, 1.0), vec![(0.0, white(0.34)), (0.35, white(0.12)), (1.0, white(0.09))]) } else { Paint::Linear((0.0, 0.0), (0.0, 1.0), vec![(0.0, white(0.95)), (0.4, white(0.45)), (1.0, black(0.06))]) } }
    pub fn hair(&self) -> Color { if self.dark { black(0.55) } else { black(0.13) } }
    /// Colours of a program's text: nothing, word of the language, name of a
    /// kind, text, number, remark, call, sign.
    pub fn code(&self) -> [Color; 8] {
        if self.dark { [white(0.92), hex(0xff7ab6), hex(0x7fdcff), hex(0xffb27a), hex(0xd6b3ff), white(0.42), hex(0x8ef0b0), white(0.65)] } else { [hex(0x1b1a20), hex(0xc4006a), hex(0x0072a8), hex(0xb35300), hex(0x7a35d0), hex(0x8b8a94), hex(0x1a8744), hex(0x55545e)] }
    }
}
