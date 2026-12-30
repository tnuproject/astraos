//! Films and what the camera sees: Android draws them into a texture of its own kind, here they become a picture that a view
//! shows under the name "live:NAME", like the films of a computer.
use gfx::{rect, Image};
use std::collections::HashMap;
use std::ffi::c_char;
use std::sync::Arc;

#[link(name = "GLESv3")]
extern "C" {
    fn glGenTextures(n: i32, t: *mut u32); fn glDeleteTextures(n: i32, t: *const u32); fn glBindTexture(k: u32, t: u32); fn glTexParameteri(k: u32, p: u32, v: i32); fn glUseProgram(p: u32); fn glDrawArrays(k: u32, a: i32, n: i32);
    fn glCreateShader(k: u32) -> u32; fn glShaderSource(s: u32, n: i32, t: *const *const c_char, l: *const i32); fn glCompileShader(s: u32); fn glCreateProgram() -> u32; fn glAttachShader(p: u32, s: u32); fn glLinkProgram(p: u32); fn glGetProgramiv(p: u32, k: u32, v: *mut i32); fn glGetUniformLocation(p: u32, n: *const c_char) -> i32; fn glUniformMatrix4fv(at: i32, n: i32, t: u8, v: *const f32);
    fn glGetProgramInfoLog(p: u32, n: i32, l: *mut i32, t: *mut c_char); fn glGenVertexArrays(n: i32, v: *mut u32); fn glBindVertexArray(v: u32);
}
const OES: u32 = 0x8D65;
const VERT: &std::ffi::CStr = c"#version 300 es\nuniform mat4 m; out vec2 t; void main() { vec2 p = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)); t = (m * vec4(p.x, 1.0 - p.y, 0.0, 1.0)).xy; gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0); }";
const FRAG: &std::ffi::CStr = c"#version 300 es\n#extension GL_OES_EGL_image_external_essl3 : require\nprecision mediump float; uniform samplerExternalOES s; in highp vec2 t; out vec4 c; void main() { c = vec4(texture(s, t).rgb, 1.0); }";
#[derive(Default)]
pub struct Films { prog: u32, at: i32, vao: u32, all: HashMap<String, (u32, Option<Arc<Image>>)> }
impl Films {
    /// The texture for this film: Android draws into it from now on.
    pub fn make(&mut self, name: &str) -> u32 { self.drop(name); let mut t = 0; unsafe { glGenTextures(1, &mut t); glBindTexture(OES, t); for (k, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] { glTexParameteri(OES, k, v); } glBindTexture(OES, 0); } self.all.insert(name.into(), (t, None)); t }
    pub fn drop(&mut self, name: &str) { if let Some((t, _)) = self.all.remove(name) { unsafe { glDeleteTextures(1, &t); } gfx::assets::set_live(name, None); } }
    fn ready(&mut self) -> bool {
        if self.prog != 0 { return self.at >= 0; } unsafe { let p = glCreateProgram(); for (k, s) in [(0x8B31, VERT), (0x8B30, FRAG)] { let h = glCreateShader(k); glShaderSource(h, 1, &s.as_ptr(), std::ptr::null()); glCompileShader(h); glAttachShader(p, h); } glLinkProgram(p); let mut ok = 0; glGetProgramiv(p, 0x8B82, &mut ok); self.prog = p; self.at = if ok != 0 { glGetUniformLocation(p, c"m".as_ptr()) } else { let mut b = [0 as c_char; 400]; glGetProgramInfoLog(p, 399, std::ptr::null_mut(), b.as_mut_ptr()); crate::card::log(&format!("films: {}", std::ffi::CStr::from_ptr(b.as_ptr() as *const c_char).to_string_lossy())); -1 }; glGenVertexArrays(1, &mut self.vao); } self.at >= 0
    }
    /// There is a new picture in the texture. `m`: how Android says that it lies in there.
    pub fn new(&mut self, name: &str, w: i32, h: i32, m: &[f32; 16]) -> bool {
        if w < 1 || h < 1 || !self.ready() { return false; } let (p, at, vao) = (self.prog, self.at, self.vao); let Some((t, i)) = self.all.get_mut(name) else { return false }; let k = (1920.0 / w.max(h) as f32).min(1.0); let (w, h) = (((w as f32 * k) as i32).max(1), ((h as f32 * k) as i32).max(1));
        if i.as_ref().is_none_or(|i| (i.w, i.h) != (w, h)) { *i = gfx::gl::hollow(w, h, true); } let Some(i) = i else { return false }; let t = *t;
        let ok = gfx::gl::onto(i, || unsafe { glUseProgram(p); glBindVertexArray(vao); glBindTexture(OES, t); glUniformMatrix4fv(at, 1, 0, m.as_ptr()); glDrawArrays(5, 0, 4); glBindTexture(OES, 0); glUseProgram(0); });
        if ok { let r = rect(0.0, 0.0, w as f32, h as f32); gfx::assets::set_live(name, Some(gfx::assets::Live { w: w as f32, h: h as f32, layers: vec![(i.clone(), r, r)] })); } ok
    }
}
