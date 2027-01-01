//! The same pictures, drawn by the graphics card (OpenGL ES 3).
//!
//! It takes the same lists as the processor's renderer and follows the same
//! rules: only what has changed, in the same order, glass taken where it lies.
//! Every shape is one rectangle with numbers; what is seen of it is worked out
//! for each pixel by one small program, so a whole screen is a few calls.
//!
//! One thread owns the card (`start`). A picture whose pixels live there is
//! fetched back when somebody asks for them.
use crate::geom::*;
use crate::image::{Image, FAR, HERE, NEAR};
use crate::list::*;
use crate::path::Mask;
use crate::shape::Shape;
use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{c_char, c_void, CStr, CString};
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

macro_rules! api { ($($n:ident $s:literal ($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => {
    #[allow(non_snake_case)] pub struct Api { $($n: unsafe extern "C" fn($($t),*) $(-> $r)?,)* ext: Option<unsafe extern "C" fn(u32, *mut c_void)> }
    #[allow(clippy::missing_transmute_annotations, clippy::too_many_arguments)]
    impl Api {
        fn load(f: &dyn Fn(&CStr) -> *const c_void) -> Result<Api, String> { unsafe { Ok(Api { $($n: { let p = f($s); if p.is_null() { return Err(format!("no {:?}", $s)); } std::mem::transmute(p) },)* ext: { let p = f(c"glEGLImageTargetTexture2DOES"); if p.is_null() { None } else { Some(std::mem::transmute(p)) } } }) } }
        $(fn $n(&self, $($a: $t),*) $(-> $r)? { unsafe { (self.$n)($($a),*) } })*
    } } }
api! {
    active c"glActiveTexture" (t: u32); attach c"glAttachShader" (p: u32, s: u32); bind_attr c"glBindAttribLocation" (p: u32, i: u32, n: *const c_char);
    bind_buf c"glBindBuffer" (t: u32, b: u32); bind_fbo c"glBindFramebuffer" (t: u32, f: u32); bind_tex c"glBindTexture" (t: u32, i: u32); bind_vao c"glBindVertexArray" (v: u32);
    blend_func c"glBlendFunc" (a: u32, b: u32); blit c"glBlitFramebuffer" (a: i32, b: i32, c: i32, d: i32, e: i32, f: i32, g: i32, h: i32, m: u32, i: u32); buf_data c"glBufferData" (t: u32, n: isize, p: *const c_void, u: u32);
    clear c"glClear" (m: u32); clear_color c"glClearColor" (r: f32, g: f32, b: f32, a: f32); compile c"glCompileShader" (s: u32); new_prog c"glCreateProgram" () -> u32; new_shader c"glCreateShader" (t: u32) -> u32;
    del_fbo c"glDeleteFramebuffers" (n: i32, f: *const u32); del_tex c"glDeleteTextures" (n: i32, t: *const u32);
    disable c"glDisable" (c: u32); enable c"glEnable" (c: u32); draw c"glDrawArrays" (m: u32, f: i32, n: i32); draw_many c"glDrawArraysInstanced" (m: u32, f: i32, n: i32, k: i32); attr_on c"glEnableVertexAttribArray" (i: u32);
    finish c"glFinish" (); flush c"glFlush" (); fbo_tex c"glFramebufferTexture2D" (t: u32, a: u32, tt: u32, i: u32, l: i32); gen_bufs c"glGenBuffers" (n: i32, b: *mut u32); gen_fbos c"glGenFramebuffers" (n: i32, b: *mut u32); gen_texs c"glGenTextures" (n: i32, b: *mut u32); gen_vaos c"glGenVertexArrays" (n: i32, b: *mut u32); mipmap c"glGenerateMipmap" (t: u32);
    fbo_ok c"glCheckFramebufferStatus" (t: u32) -> u32; error c"glGetError" () -> u32; get_int c"glGetIntegerv" (n: u32, v: *mut i32); prog_log c"glGetProgramInfoLog" (p: u32, n: i32, l: *mut i32, b: *mut c_char); prog_get c"glGetProgramiv" (p: u32, n: u32, v: *mut i32); shader_log c"glGetShaderInfoLog" (p: u32, n: i32, l: *mut i32, b: *mut c_char); shader_get c"glGetShaderiv" (p: u32, n: u32, v: *mut i32); get_str c"glGetString" (n: u32) -> *const u8; uniform_at c"glGetUniformLocation" (p: u32, n: *const c_char) -> i32;
    link c"glLinkProgram" (p: u32); pixel_store c"glPixelStorei" (n: u32, v: i32); read c"glReadPixels" (x: i32, y: i32, w: i32, h: i32, f: u32, t: u32, p: *mut c_void); scissor c"glScissor" (x: i32, y: i32, w: i32, h: i32); source c"glShaderSource" (s: u32, n: i32, p: *const *const c_char, l: *const i32);
    tex_image c"glTexImage2D" (t: u32, l: i32, i: i32, w: i32, h: i32, b: i32, f: u32, ty: u32, p: *const c_void); tex_param c"glTexParameteri" (t: u32, n: u32, v: i32); tex_sub c"glTexSubImage2D" (t: u32, l: i32, x: i32, y: i32, w: i32, h: i32, f: u32, ty: u32, p: *const c_void);
    uni_i c"glUniform1i" (l: i32, v: i32); uni_2f c"glUniform2f" (l: i32, a: f32, b: f32); uni_4f c"glUniform4f" (l: i32, a: f32, b: f32, c: f32, d: f32); uni_2fv c"glUniform2fv" (l: i32, n: i32, p: *const f32); use_prog c"glUseProgram" (p: u32); attr_div c"glVertexAttribDivisor" (i: u32, d: u32); attr_ptr c"glVertexAttribPointer" (i: u32, n: i32, t: u32, z: u8, s: i32, p: *const c_void); viewport c"glViewport" (x: i32, y: i32, w: i32, h: i32);
}
const TEX: u32 = 0x0DE1; const FBO: u32 = 0x8D40; const ARR: u32 = 0x8892; const SCISSOR: u32 = 0x0C11; const BLEND: u32 = 0x0BE2; const RGBA: u32 = 0x1908; const RED: u32 = 0x1903; const BYTE: u32 = 0x1401;

/// A picture on the card.
pub struct Tex { id: u32, fbo: u32, w: i32, h: i32, /// smaller copies: 0 = has no room for them, 1 = old, 2 = fresh
    mips: u8, /// the room for the smaller copies is there: it is made when one is asked for the first time
    full: bool, /// its bytes are in the order of our memory (they were sent, not drawn)
    raw: bool, round: u32, seen: u32 }
static ROUND: AtomicU32 = AtomicU32::new(0);
static DEAD: Mutex<Vec<(u32, u32, u32)>> = Mutex::new(vec![]);
/// Pictures that were let go somewhere else.
static LOST: Mutex<Vec<u64>> = Mutex::new(vec![]);
pub(crate) fn lost(id: u64) { LOST.lock().unwrap().push(id); }
impl Drop for Tex { fn drop(&mut self) { DEAD.lock().unwrap().push((self.round, self.id, self.fbo)); } }

/// What lies below a piece of glass, on the card.
pub struct Under { raw: Tex, side: Tex, pub out: Tex }
/// Glass that is gone leaves its memory to the next: while something moves there is another one with every picture, and new memory each time takes long.
static LEFT: Mutex<Vec<Tex>> = Mutex::new(vec![]);
impl Drop for Under { fn drop(&mut self) { let mut l = LEFT.lock().unwrap(); for t in [&mut self.raw, &mut self.side, &mut self.out] { if t.round == ROUND.load(Relaxed) && t.w > 1 { l.push(std::mem::replace(t, Tex { id: 0, fbo: 0, w: 0, h: 0, mips: 0, full: false, raw: false, round: u32::MAX, seen: 0 })); } } } }

/// Many small masks side by side, each with an empty edge. They are gathered in
/// memory and handed over together.
struct Page { t: Tex, x: i32, y: i32, row: i32, at: HashMap<usize, (i32, i32, Arc<Mask>)>, a: Vec<u8>, new: IRect }
impl Page {
    fn put(&mut self, m: &Mask) -> Option<(i32, i32)> {
        let z = self.t.w; let (w, h) = (m.w + 2, m.h + 2); if self.x + w > z { self.x = 0; self.y += self.row; self.row = 0; } if self.y + h > z || w > z { return None; } let (x, y) = (self.x, self.y); self.x += w; self.row = self.row.max(h);
        for r in 0..h { let l = &mut self.a[((y + r) * z + x) as usize..][..w as usize]; l.fill(0); if r > 0 && r < h - 1 { l[1..w as usize - 1].copy_from_slice(&m.a[((r - 1) * m.w) as usize..][..m.w as usize]); } } self.new = self.new.or(&irect(x, y, x + w, y + h)); Some((x + 1, y + 1))
    }
    fn send(&mut self, a: &Api) { let r = std::mem::take(&mut self.new); if r.is_empty() { return; } a.active(0x84C1); a.bind_tex(TEX, self.t.id); a.pixel_store(0x0CF2, self.t.w); a.tex_sub(TEX, 0, r.x0, r.y0, r.w(), r.h(), RED, BYTE, self.a[(r.y0 * self.t.w + r.x0) as usize..].as_ptr() as _); a.pixel_store(0x0CF2, 0); }
}
struct Prog { id: u32, u: [i32; 6] }
pub struct Gl { a: Api, round: u32, many: Prog, wide: Prog, down: Prog, blur: Prog, light: Prog, wave: Prog, two: Option<[Tex; 2]>, /// the sheets that drops are cut from, and for which item each of them is
    pour: Prog, sheets: Vec<Tex>, cuts: Vec<(usize, usize)>, wet: bool, /// the rows of what is drawn on count from below, and there are so many
    up: Option<i32>, vao: u32, bare: u32, buf: u32, pics: HashMap<u64, Tex>, fixed: Page, brief: Page, big: Vec<(usize, Tex, Arc<Mask>)>, lut: Tex, rows: HashMap<u64, i32>, v: Vec<f32>, on: [u32; 2], size: (i32, i32), most: i32, frame: u32, /// where the dots of what is drawn on now lie, and whether that is the small one
    at: [f32; 4], little: bool, /// the card works in tiles (a phone): see `tiled`
    tiles: bool, /// what is drawn now lies on this bent sheet
    bent: Option<Arc<Bend>>, low: Option<Tex>, spare: Vec<Tex>, /// calls for the last picture
    pub calls: u32 }
thread_local! { static GL: RefCell<Option<Box<Gl>>> = const { RefCell::new(None) }; }

const VERT: &str = r#"
in vec4 aB, aS, aSr, aC, aCr, aI, aIr, aP, aM, aK;
uniform vec2 uSize; uniform highp vec4 uAt;
flat out highp vec4 vS, vSq, vSn, vC, vCq, vCn, vI, vIq, vIn, vP, vM, vK;
// a corner: how far it reaches, and how gently it bends
void corners(vec4 r, vec4 rad, out vec4 q, out vec4 n) {
    float half_ = max(min(r.z, r.w) * 0.5, 0.0); vec4 c = clamp(rad, 0.0, half_); vec4 k = clamp((half_ - c) / max(0.4 * c, 1e-4), 0.0, 1.0);
    vec4 on = step(0.01, c); q = c * (1.0 + 0.4 * k) * on; n = 2.0 + k * on;
}
void main() {
    vec2 u = vec2(float(gl_VertexID & 1), float(gl_VertexID >> 1)); vec2 p = mix(aB.xy, aB.zw, u);
    vS = aS; corners(aS, aSr, vSq, vSn); vC = aC; corners(aC, aCr, vCq, vCn); vI = aI; corners(aI, aIr, vIq, vIn); vP = aP; vM = aM; vK = aK;
    gl_Position = vec4((p / uSize * 2.0 - 1.0) * vec2(1.0, sign(uAt.y)), 0.0, 1.0);
}"#;
const FRAG: &str = r#"
flat in highp vec4 vS, vSq, vSn, vC, vCq, vCn, vI, vIq, vIn, vP, vM, vK;
uniform sampler2D uPic, uMask, uLut; uniform highp vec4 uAt;
// a bent sheet: from the dot on the screen to that of the sheet (three rows), and whether there is one
uniform highp vec2 uBend[6];
out vec4 o;
// how many dots of the screen there are to one of the sheet
float gZ = 1.0;
float cov(vec4 r, vec4 q4, vec4 n4, vec2 p) {
    float l = (p.x - r.x) * gZ, e = (r.x + r.z - p.x) * gZ, t = (p.y - r.y) * gZ, b = (r.y + r.w - p.y) * gZ;
    float cy = clamp(min(t + 0.5, 1.0) + min(b + 0.5, 1.0) - 1.0, 0.0, 1.0); float k = min(min(l + 0.5, e + 0.5), cy); float h = min(l, e), v = min(t, b);
    vec2 c = t < b ? (l < e ? vec2(q4.x, n4.x) : vec2(q4.y, n4.y)) : (l < e ? vec2(q4.w, n4.w) : vec2(q4.z, n4.z)); float q = c.x * gZ, n = c.y;
    if (h < q && v < q) {
        float u = (q - h) / q, w = (q - v) / q, d;
        if (n < 2.001) d = q - q * sqrt(u * u + w * w);
        else { float pu, pw; if (n > 2.999) { pu = u * u; pw = w * w; } else { pu = pow(u, n - 1.0); pw = pow(w, n - 1.0); }
            float f = max(pu * u + pw * w, 1e-9), f1 = pow(f, 1.0 / n); d = q * (1.0 - f1) * (f / max(f1, 1e-6)) / max(sqrt(pu * pu + pw * pw), 1e-6); }
        k = min(k, d + 0.5);
    }
    return clamp(k, 0.0, 1.0);
}
vec4 ink(vec2 p) {
    int k = int(vK.y); if (k == 0) return vP; float t;
    if (k == 1) t = clamp(p.x * vP.x + p.y * vP.y + vP.z, 0.0, 1.0);
    else if (k == 2) t = clamp(length((p - vP.xy) * vP.zw), 0.0, 1.0);
    else t = fract(atan(p.y - vP.y, p.x - vP.x) / 6.28318530718 + vP.z);
    return textureLod(uLut, vec2((t * 255.0 + 0.5) / 256.0, (vK.z + 0.5) / 256.0), 0.0);
}
vec2 erf2(vec2 x) { vec2 s = sign(x), a = abs(x); x = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a; x *= x; return s - s / (x * x); }
// the shadow of a rectangle with round corners: exact along x, in steps along y
float shade(vec2 p, vec4 r, float rad, float sg) {
    vec2 h = r.zw * 0.5; p -= r.xy + h; float lo = p.y - h.y, hi = p.y + h.y; float a = clamp(-3.0 * sg, lo, hi), b = clamp(3.0 * sg, lo, hi); float st = (b - a) / 8.0, y = a + st * 0.5, v = 0.0;
    for (int i = 0; i < 8; i++) { float d = min(h.y - rad - abs(p.y - y), 0.0); float c = h.x - rad + sqrt(max(0.0, rad * rad - d * d)); vec2 g = 0.5 + 0.5 * erf2((p.x + vec2(-c, c)) * (0.70710678 / sg)); v += (g.y - g.x) * exp(-y * y / (2.0 * sg * sg)) / (2.50662827 * sg) * st; y += st; }
    return clamp(v, 0.0, 1.0);
}
float bayer(vec2 p) {
    uvec2 i = uvec2(floor(p)); uint x = i.x ^ i.y, y = i.y; uint m = ((x & 1u) << 5) | ((y & 1u) << 4) | ((x & 2u) << 2) | ((y & 2u) << 1) | ((x & 4u) >> 1) | ((y & 4u) >> 2);
    return (float(m) + 0.5) / 64.0;
}
void main() {
    vec2 d0 = gl_FragCoord.xy * uAt.xy + uAt.zw, p = d0; int k = int(vK.x); vec4 c; float a = 1.0;
    if (uBend[5].x > 0.5) {
        vec3 s = vec3(d0, 1.0); float w = dot(vec3(uBend[3], uBend[4].x), s); p = vec2(dot(vec3(uBend[0], uBend[1].x), s), dot(vec3(uBend[1].y, uBend[2]), s)) / max(w, 1e-4);
        gZ = 2.0 / max(length(dFdx(p)) + length(dFdy(p)), 0.02) * uAt.x; if (w < 1e-3) { o = vec4(0.0); return; }
    }
    if (k == 0) { c = ink(p); a = cov(vS, vSq, vSn, p); }
    else if (k == 1) { a = cov(vS, vSq, vSn, p); if (vI.z > 0.0 && vI.w > 0.0) a = max(a - cov(vI, vIq, vIn, p), 0.0); c = ink(p); }
    else if (k == 2) { c = vP; a = shade(p, vS, vM.y, vM.x); if (vI.z > 0.0) a *= 1.0 - cov(vI, vIq, vIn, p); }
    else if (k == 3) {
        vec2 z = vec2(textureSize(uPic, 0)); vec2 u = p * vM.xz + vM.yw;
        if (vK.z >= 0.0 && vM.x > 1.001) { vec2 d = vM.xz * 0.25, e = vec2(d.x, -d.y); c = (textureLod(uPic, (u - d) / z, vK.z) + textureLod(uPic, (u + d) / z, vK.z) + textureLod(uPic, (u - e) / z, vK.z) + textureLod(uPic, (u + e) / z, vK.z)) * 0.25; }
        else if (vK.z >= 0.0) c = textureLod(uPic, u / z, vK.z);
        else { int n = int(-vK.z); c = vec4(0.0); for (int j = 0; j < n; j++) for (int i = 0; i < n; i++) c += textureLod(uPic, (u + ((vec2(float(i), float(j)) + 0.5) / float(n) - 0.5) * vM.xz) / z, 0.0); c /= float(n * n); }
        if (vK.y == 1.0) c = vP * c.a; else if (vK.y == 2.0) c = vec4(c.rgb, 1.0); a = vK.w * cov(vS, vSq, vSn, p);
    }
    else if (k == 4) { a = vK.w == 0.0 ? texelFetch(uMask, ivec2(floor(p) + vM.xy), 0).r : textureLod(uMask, clamp(p * vM.z + vM.xy, vS.xy, vS.xy + vS.zw) / vec2(textureSize(uMask, 0)), 0.0).r; a += a * (1.0 - a) * vM.w; c = ink(p); }
    else {
        // (writing made of glass: its edges bend what is behind, and draw it in from further inside)
        if (vP.z > 0.0 && vM.w > 0.0) { vec2 q = p + vP.xy, z = vec2(textureSize(uMask, 0)); float e = vM.w * 0.5; d0 += vM.w * 1.6 * vec2(textureLod(uMask, (q + vec2(e, 0.0)) / z, 0.0).r - textureLod(uMask, (q - vec2(e, 0.0)) / z, 0.0).r, textureLod(uMask, (q + vec2(0.0, e)) / z, 0.0).r - textureLod(uMask, (q - vec2(0.0, e)) / z, 0.0).r); }
        c = textureLod(uPic, (d0 * vM.x - vM.yz) / vec2(textureSize(uPic, 0)), 0.0);
        // an uneven rounding that the eye does not see: smooth light without steps
        c = vec4(floor(c.rgb * 255.0 + bayer(p)) / 255.0, 1.0); a = vK.w * (vP.z > 0.0 ? texelFetch(uMask, ivec2(floor(p) + vP.xy), 0).r : cov(vS, vSq, vSn, p));
    }
    if (vC.z > 0.0) a *= cov(vC, vCq, vCn, p);
    o = c * a; if (k == 2 || k != 3 && k != 5 && vK.y > 0.0) o.rgb += (bayer(p) - 0.5) / 255.0 * step(1e-5, a * c.a);
}"#;
/// The inside of something large, where there are no edges and no corners to be worked out: a picture, glass, or colour. Most of a
/// screen is that, and the long program above would be asked for every dot of it.
const WIDE: &str = r#"
flat in highp vec4 vP, vM, vK;
uniform sampler2D uPic, uLut; uniform highp vec4 uAt;
out vec4 o;
void main() {
    vec2 p = gl_FragCoord.xy * uAt.xy + uAt.zw; int k = int(vK.x); vec4 c = vP;
    if (k == 3) { c = textureLod(uPic, (p * vM.xz + vM.yw) / vec2(textureSize(uPic, 0)), max(vK.z, 0.0)); if (vK.y == 2.0) c.a = 1.0; c *= vK.w; }
    else {
        if (k == 5) c = vec4(textureLod(uPic, (p * vM.x - vM.yz) / vec2(textureSize(uPic, 0)), 0.0).rgb, 1.0) * vK.w;
        else if (vK.y > 0.0) c = textureLod(uLut, vec2(((vK.y == 1.0 ? clamp(p.x * vP.x + p.y * vP.y + vP.z, 0.0, 1.0) : clamp(length((p - vP.xy) * vP.zw), 0.0, 1.0)) * 255.0 + 0.5) / 256.0, (vK.z + 0.5) / 256.0), 0.0);
        if (k == 5 || vK.y > 0.0) c.rgb += (fract(52.9829189 * fract(dot(floor(p), vec2(0.06711056, 0.00583715)))) - 0.5) / 255.0 * step(1e-5, c.a);
    }
    o = c;
}"#;
const FLAT: &str = r#"
void main() { vec2 u = vec2(float((gl_VertexID << 1) & 2), float(gl_VertexID & 2)); gl_Position = vec4(u * 2.0 - 1.0, 0.0, 1.0); }"#;
/// Smaller: the mean of `uK.x` by `uK.x` pixels.
const DOWN: &str = r#"
uniform sampler2D uPic; uniform vec4 uK; out vec4 o;
void main() {
    float f = uK.x; vec2 z = vec2(textureSize(uPic, 0)); vec2 c = (floor(gl_FragCoord.xy) + uK.yz) * f;
    if (f < 1.5) { o = vec4(textureLod(uPic, (c + 0.5) / z, 0.0).rgb, 1.0); return; }
    int n = int(f) / 2; vec3 s = vec3(0.0); for (int j = 0; j < n; j++) for (int i = 0; i < n; i++) s += textureLod(uPic, (c + vec2(float(i), float(j)) * 2.0 + 1.0) / z, 0.0).rgb; o = vec4(s / float(n * n), 1.0);
}"#;
/// One way of a blur; the second way changes the light as well.
const BLUR: &str = r#"
uniform sampler2D uPic; uniform vec2 uDir; uniform vec2 uTap[24]; uniform int uN; uniform vec4 uLook; uniform vec4 uTint; out vec4 o;
void main() {
    vec2 z = vec2(textureSize(uPic, 0)); vec2 p = gl_FragCoord.xy; vec3 s = textureLod(uPic, p / z, 0.0).rgb * uTap[0].y;
    for (int i = 1; i < uN; i++) { vec2 d = uDir * uTap[i].x; s += (textureLod(uPic, (p + d) / z, 0.0).rgb + textureLod(uPic, (p - d) / z, 0.0).rgb) * uTap[i].y; }
    if (uLook.x > 1.5) { vec4 v = vec4(s, 1.0); s = vec3(dot(vec4(uTap[4], uTap[5]), v), dot(vec4(uTap[6], uTap[7]), v), dot(vec4(uTap[8], uTap[9]), v)); }
    else if (uLook.x > 0.0) { float y = dot(s, vec3(0.3, 0.59, 0.11)); s = (y + (s - y) * uLook.y) * uLook.z; s = mix(s, uTint.rgb, uTint.a); }
    o = vec4(clamp(s, 0.0, 1.0), 1.0);
}"#;

/// Between the light of our pictures (sRGB, white = 1) and that of a screen or a film with HDR: BT.2020 colours, and
/// the PQ curve, whose 1 is 10000 candelas on each square metre. `uLook`: which way, how bright our white is.
const LIGHT: &str = r#"
uniform sampler2D uPic; uniform vec4 uK, uLook; out vec4 o;
const mat3 WIDE = mat3(0.627404, 0.069097, 0.016391, 0.329283, 0.919540, 0.088013, 0.043313, 0.011362, 0.895595);
const mat3 NARROW = mat3(1.660491, -0.124550, -0.018151, -0.587641, 1.132900, -0.100579, -0.072850, -0.008349, 1.118730);
vec3 pq(vec3 y) { vec3 p = pow(clamp(y, 0.0, 1.0), vec3(0.1593017578125)); return pow((0.8359375 + 18.8515625 * p) / (1.0 + 18.6875 * p), vec3(78.84375)); }
vec3 unpq(vec3 e) { vec3 p = pow(clamp(e, 0.0, 1.0), vec3(1.0 / 78.84375)); return pow(max(p - 0.8359375, 0.0) / (18.8515625 - 18.6875 * p), vec3(1.0 / 0.1593017578125)); }
void main() {
    vec2 u = (gl_FragCoord.xy - uK.xy) / uK.zw; if (u.x < 0.0 || u.y < 0.0 || u.x > 1.0 || u.y > 1.0) { o = vec4(0.0, 0.0, 0.0, uLook.z); return; }
    vec4 c = textureLod(uPic, u, 0.0); if (uLook.x > 2.5) { o = vec4(c.rgb, 1.0); return; } if (c.a < 0.002) { o = vec4(0.0); return; } vec3 v = c.rgb / c.a;
    if (uLook.x < 1.5) { o = vec4(pq(WIDE * pow(max(v, 0.0), vec3(2.2)) * uLook.y / 10000.0) * c.a, c.a); return; }
    // (what is brighter than our white is pressed together below it; the hue stays)
    vec3 l = max(NARROW * unpq(v) * 10000.0 / uLook.y, 0.0); float m = max(l.r, max(l.g, l.b)); if (m > 0.75) { float x = (m - 0.75) * 4.0; l *= (0.75 + 0.25 * x / (x + 1.0)) / m; }
    o = vec4(pow(l, vec3(1.0 / 2.2)) * c.a, c.a);
}"#;

/// A ring on water between two pictures: the one within it is `uPic`, the one around it `uMask`. `uK`: how large, and whether the rows count
/// from below; `uLook`: the middle, how far, how broad; `uTint`: how far it pushes, how much light it catches.
const WAVE: &str = r#"
uniform sampler2D uPic, uMask; uniform vec4 uK, uLook, uTint; out vec4 o;
void main() {
    vec2 z = uK.xy; vec2 p = gl_FragCoord.xy; if (uK.z > 0.5) p.y = z.y - p.y;
    vec2 d = p - uLook.xy; float l = max(length(d), 0.5); vec2 n = d / l; float t = (l - uLook.z) / uLook.w;
    // the front, which enlarges like a drop, and the smaller rings that follow it; `s`: how steep the water is here
    float e = exp(-t * t * 1.6); float u = min(t + 0.6, 0.0); float s = -1.3 * t * e + 0.62 * sin(u * 2.0) * exp(u * 0.34); float far = uTint.x * s;
    float m = smoothstep(-0.55, 0.4, t); vec4 a, b;
    if (abs(far) < 0.25) { a = textureLod(uPic, p / z, 0.0); b = textureLod(uMask, p / z, 0.0); }
    else {
        // (each colour is bent a little differently, as in glass)
        vec2 r = (p + n * far * 1.07) / z, g = (p + n * far) / z, c = (p + n * far * 0.93) / z;
        vec4 x = textureLod(uPic, g, 0.0), y = textureLod(uMask, g, 0.0);
        a = vec4(textureLod(uPic, r, 0.0).r, x.g, textureLod(uPic, c, 0.0).b, x.a); b = vec4(textureLod(uMask, r, 0.0).r, y.g, textureLod(uMask, c, 0.0).b, y.a);
    }
    // light: a fine bright line on the crest, and a glow that trails behind it; what is seen in it keeps its own colours
    float glow = t > 0.0 ? exp(-t * t * 7.0) : exp(t * 0.85); float line = exp(-pow((t + 0.1) * 3.4, 2.0)) * (0.6 + 0.4 * max(dot(n, vec2(-0.35, -0.94)), 0.0));
    o = mix(a, b, m); o.rgb += uTint.y * (1.0 - 0.6 * o.rgb) * (o.rgb * 0.75 * glow + vec3(0.88, 0.95, 1.0) * (0.13 * glow + 0.52 * line)); o.rgb = min(o.rgb, vec3(1.0)); o.a = max(o.a, max(o.r, max(o.g, o.b)));
}"#;

/// A drop cut out of a sheet. `uK`: how large the surface is, whether its rows count from below, how opaque; `uLook`: where the sheet lies.
const POUR: &str = r#"
uniform sampler2D uPic; uniform vec4 uK, uLook; uniform vec2 uB[13]; out vec4 o;
// how far from the edge, less than nothing within; corners as everywhere (see `corners`)
float box(vec2 p, vec2 h, vec4 rad) {
    float c = p.y < 0.0 ? (p.x < 0.0 ? rad.x : rad.y) : (p.x < 0.0 ? rad.w : rad.z); float hf = min(h.x, h.y); c = min(c, hf); float k = clamp((hf - c) / max(0.4 * c, 1e-4), 0.0, 1.0); float q = max(c * (1.0 + 0.4 * k), 1e-3), n = 2.0 + k;
    vec2 a = h - abs(p); if (a.x < q && a.y < q) { vec2 u = (q - a) / q; return q * (pow(pow(u.x, n) + pow(u.y, n), 1.0 / n) - 1.0); } return -min(a.x, a.y);
}
float field(vec2 p) {
    vec2 g = p - uB[0]; vec2 r = uB[4]; g = vec2(g.x * r.x + g.y * r.y, g.y * r.x - g.x * r.y); float d = box(g, uB[1], vec4(uB[2], uB[3])); if (abs(uB[10].x) > 0.05) d += uB[10].x * sin(2.0 * atan(g.y, g.x) + 0.8);
    if (uB[6].x > 0.0) { float e = box(p - uB[5], uB[6], vec4(uB[7].x)); float k = max(uB[7].y, 1e-3); float h = max(k - abs(d - e), 0.0) / k; d = min(d, e) - h * h * k * 0.25; }
    return d;
}
vec4 see(vec2 p, float blur) {
    vec2 u = (p - uLook.xy) / uLook.zw; if (blur < 0.5) return textureLod(uPic, u, 0.0); vec2 e = blur * 0.55 / uLook.zw; float l = max(log2(blur) - 0.7, 0.0);
    return (textureLod(uPic, u, l) * 2.0 + textureLod(uPic, u + vec2(e.x, e.y * 0.4), l) + textureLod(uPic, u + vec2(-e.y * 0.0 - e.x * 0.4, e.y), l) + textureLod(uPic, u - vec2(e.x, e.y * 0.4), l) + textureLod(uPic, u + vec2(e.x * 0.4, -e.y), l)) / 6.0;
}
void main() {
    vec2 p = gl_FragCoord.xy; if (uK.z > 0.5) p.y = uK.y - p.y; float d = field(p); vec2 n = vec2(dFdx(d), dFdy(d)); if (uK.z > 0.5) n.y = -n.y; n /= max(length(n), 1e-4);
    float a = clamp(0.5 - d, 0.0, 1.0); vec4 c = vec4(0.0); float lens = uB[8].x;
    if (a > 0.0) {
        float x = 1.0 - clamp(-d / uB[8].y, 0.0, 1.0); float far = lens * x * x; c = see(p - n * far, uB[9].x);
        if (far > 0.8) { c.r = see(p - n * far * 1.05, uB[9].x).r; c.b = see(p - n * far * 0.95, uB[9].x).b; }
        float e = clamp(1.3 - abs(d + uB[11].y) / uB[11].y, 0.0, 1.0) * uB[9].y * (0.62 + 0.38 * dot(n, vec2(-0.5, -0.87))); c.rgb += (c.a - c.rgb) * clamp(e, 0.0, 1.0); c *= a;
    }
    if (uB[10].y > 0.0 && a < 1.0) { float z = field(p - vec2(0.0, uB[12].x)) / (uB[11].x * 1.41421356); float t = 1.0 / (1.0 + 0.47047 * abs(z)); float f = (((0.7478556 * t - 0.0958798) * t + 0.3480242) * t) * exp(-z * z); c.a += (1.0 - a) * uB[10].y * 0.5 * (z < 0.0 ? 2.0 - f : f); }
    o = c * uK.w;
}"#;

impl Api {
    fn program(&self, head: &str, v: &str, f: &str, attrs: &[&CStr], names: [&CStr; 6]) -> Result<Prog, String> {
        let p = self.new_prog();
        for (t, s) in [(0x8B31u32, v), (0x8B30, f)] {
            let h = self.new_shader(t); let s = CString::new(format!("{head}{s}")).unwrap(); let q = s.as_ptr(); self.source(h, 1, &q, std::ptr::null()); self.compile(h);
            let mut ok = 0; self.shader_get(h, 0x8B81, &mut ok); if ok == 0 { let mut b = [0u8; 1500]; self.shader_log(h, 1499, std::ptr::null_mut(), b.as_mut_ptr() as _); return Err(CStr::from_bytes_until_nul(&b).unwrap_or(c"").to_string_lossy().into_owned()); } self.attach(p, h);
        }
        for (i, n) in attrs.iter().enumerate() { self.bind_attr(p, i as u32, n.as_ptr()); }
        self.link(p); let mut ok = 0; self.prog_get(p, 0x8B82, &mut ok); if ok == 0 { let mut b = [0u8; 1500]; self.prog_log(p, 1499, std::ptr::null_mut(), b.as_mut_ptr() as _); return Err(CStr::from_bytes_until_nul(&b).unwrap_or(c"").to_string_lossy().into_owned()); }
        Ok(Prog { id: p, u: names.map(|n| self.uniform_at(p, n.as_ptr())) })
    }
    fn tex(&self, w: i32, h: i32, kind: u8, mips: bool) -> Tex {
        let mut id = 0; self.gen_texs(1, &mut id); self.bind_tex(TEX, id); let (i, f, t) = match kind { 0 => (0x8058, RGBA, BYTE), 1 => (0x8229, RED, BYTE), 3 => (0x881A, RGBA, 0x1406), _ => (0x8059, RGBA, 0x8368) };
        self.tex_image(TEX, 0, i, w.max(1), h.max(1), 0, f, t, std::ptr::null());
        for (k, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F), (0x813D, 0)] { self.tex_param(TEX, k, v); }
        Tex { id, fbo: 0, w, h, mips: mips as u8, full: false, raw: false, round: ROUND.load(Relaxed), seen: 0 }
    }
    fn target(&self, t: &mut Tex) -> bool { if t.fbo != 0 { self.bind_fbo(FBO, t.fbo); return true; } self.gen_fbos(1, &mut t.fbo); self.bind_fbo(FBO, t.fbo); self.fbo_tex(FBO, 0x8CE0, TEX, t.id, 0); self.fbo_ok(FBO) == 0x8CD5 }
}

/// Is the card drawing? (only for the thread that owns it)
pub fn on() -> bool { GL.with(|g| g.try_borrow().map_or(true, |g| g.is_some())) }
/// Begin with the context that is current here. The name of the card is returned.
pub fn start(load: &dyn Fn(&CStr) -> *const c_void, es: bool) -> Result<String, String> {
    let a = Api::load(load)?; let name = |n: u32| { let p = a.get_str(n); if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p as _) }.to_string_lossy().into_owned() } }; let card = format!("{}, {}", name(0x1F01), name(0x1F02));
    let head = if es { "#version 300 es\nprecision highp float; precision highp int; precision highp sampler2D;\n" } else { "#version 410 core\n" }; let round = ROUND.fetch_add(1, Relaxed) + 1;
    let many = a.program(head, VERT, FRAG, &[c"aB", c"aS", c"aSr", c"aC", c"aCr", c"aI", c"aIr", c"aP", c"aM", c"aK"], [c"uSize", c"uPic", c"uMask", c"uLut", c"uAt", c"uBend"])?; let wide = a.program(head, VERT, WIDE, &[c"aB", c"aS", c"aSr", c"aC", c"aCr", c"aI", c"aIr", c"aP", c"aM", c"aK"], [c"uSize", c"uPic", c"", c"uLut", c"uAt", c""])?; let down = a.program(head, FLAT, DOWN, &[], [c"uK", c"uPic", c"", c"", c"", c""])?; let blur = a.program(head, FLAT, BLUR, &[], [c"uDir", c"uPic", c"uTap", c"uN", c"uLook", c"uTint"])?; let light = a.program(head, FLAT, LIGHT, &[], [c"uK", c"uPic", c"uLook", c"", c"", c""])?; let wave = a.program(head, FLAT, WAVE, &[], [c"uK", c"uPic", c"uMask", c"uLook", c"uTint", c""])?; let pour = a.program(head, FLAT, POUR, &[], [c"uK", c"uPic", c"uLook", c"uB", c"", c""])?;
    for (i, u) in [1, 2, 3].into_iter().enumerate() { a.use_prog(many.id); a.uni_i(many.u[u], i as i32); if u != 2 { a.use_prog(wide.id); a.uni_i(wide.u[u], i as i32); } }
    let (mut vao, mut bare, mut buf) = (0, 0, 0); a.gen_vaos(1, &mut vao); a.gen_vaos(1, &mut bare); a.gen_bufs(1, &mut buf); a.bind_vao(vao); a.bind_buf(ARR, buf); for i in 0..10 { a.attr_on(i); a.attr_ptr(i, 4, 0x1406, 0, 160, (i as usize * 16) as _); a.attr_div(i, 1); }
    a.pixel_store(0x0CF5, 1); a.pixel_store(0x0D05, 1); a.disable(0x0BD0); a.disable(0x0B71); a.disable(0x0B44); a.blend_func(1, 0x0303);
    let mut most = 0; a.get_int(0x0D33, &mut most); let page = |z: i32, a: &Api| Page { t: a.tex(z, z, 1, false), x: 0, y: 0, row: 0, at: HashMap::new(), a: vec![0; (z * z) as usize], new: irect(0, 0, z, z) }; let (fixed, brief) = (page(2048, &a), page(1024, &a)); let lut = a.tex(256, 256, 3, false); let e = a.error(); if e != 0 { return Err(format!("error {e:#x}")); }
    let g = Gl { a, round, many, wide, at: [1.0, 1.0, 0.0, 0.0], little: false, tiles: false, bent: None, low: None, spare: vec![], down, blur, light, wave, two: None, pour, sheets: vec![], cuts: vec![], wet: false, up: None, vao, bare, buf, pics: HashMap::new(), fixed, brief, big: vec![], lut, rows: HashMap::new(), v: Vec::with_capacity(40 * 512), on: [0; 2], size: (0, 0), most: most.max(2048), frame: 0, calls: 0 };
    GL.with(|c| *c.borrow_mut() = Some(Box::new(g))); Ok(card)
}
/// Give the card back. Pictures that lived there are lost and have to be drawn anew.
pub fn stop() { GL.with(|c| *c.borrow_mut() = None); ROUND.fetch_add(1, Relaxed); DEAD.lock().unwrap().clear(); }
fn with<R>(f: impl FnOnce(&mut Gl) -> R) -> Option<R> { GL.with(|c| c.try_borrow_mut().ok().and_then(|mut g| g.as_mut().map(|g| f(g)))) }
/// Wait until everything is on the picture, or only tell the card to begin.
pub fn done(wait: bool) { with(|g| if wait { g.a.finish() } else { g.a.flush() }); }
/// Did the card complain since the last time?
pub fn fault() -> Option<u32> { with(|g| { let mut f = 0; for _ in 0..8 { let e = g.a.error(); if e == 0 { break; } f = e; } f }).filter(|e| *e != 0) }
/// Memory of the card (an EGLImage) as a picture: to be shown, or drawn on.
pub fn outside(image: *mut c_void, w: i32, h: i32, opaque: bool) -> Option<Arc<Image>> {
    with(|g| {
        let f = g.a.ext?; let mut id = 0; g.a.gen_texs(1, &mut id); g.a.active(0x84C0); g.a.bind_tex(TEX, id); while g.a.error() != 0 {} unsafe { f(TEX, image); } for (k, v) in [(0x2801, 0x2601), (0x2800, 0x2601), (0x2802, 0x812F), (0x2803, 0x812F)] { g.a.tex_param(TEX, k, v); }
        let t = Tex { id, fbo: 0, w, h, mips: 0, full: false, raw: false, round: g.round, seen: g.frame }; if g.a.error() != 0 { return None; } let i = Image::elsewhere(w, h, opaque); g.pics.insert(i.id, t); Some(i)
    }).flatten()
}
/// A picture that is on the card alone; others send it what is new in it (`send`).
pub fn hollow(w: i32, h: i32, opaque: bool) -> Option<Arc<Image>> {
    with(|g| { if w < 1 || h < 1 || w > g.most || h > g.most { return None; } g.a.active(0x84C0); let t = g.a.tex(w, h, 0, true); let i = Image::elsewhere(w, h, opaque); g.pics.insert(i.id, t); Some(i) }).flatten()
}
/// Rows of dots from somebody's memory straight to the card. `turned`: red comes first in them.
/// # Safety
/// `from` has `stride` bytes for each row of the picture.
pub unsafe fn send(i: &Image, from: *const u8, stride: usize, turned: bool, r: &Region) -> bool {
    with(|g| {
        let Some(t) = g.pics.get_mut(&i.id) else { return false }; let a = &g.a; a.active(0x84C0); a.bind_tex(TEX, t.id); a.pixel_store(0x0CF2, (stride / 4) as i32); let (x, z) = if turned { (0x1903, 0x1905) } else { (0x1905, 0x1903) };
        for (k, v) in [(0x8E42, x), (0x8E43, 0x1904), (0x8E44, z), (0x8E45, if i.opaque { 1 } else { 0x1906 })] { a.tex_param(TEX, k, v); } t.raw = !turned;
        for r in &r.0 { let r = r.and(&i.rect()); if r.is_empty() { continue; } a.tex_sub(TEX, 0, r.x0, r.y0, r.w(), r.h(), RGBA, BYTE, unsafe { from.add(r.y0 as usize * stride + r.x0 as usize * 4) } as _); } a.pixel_store(0x0CF2, 0); if t.mips == 2 { t.mips = 1; } true
    }).unwrap_or(false)
}
/// Has the card this picture?
pub(crate) fn has(id: u64) -> bool { with(|g| g.pics.contains_key(&id)).unwrap_or(false) }
/// How many pictures the card holds for us, and in how many bytes.
pub fn held() -> (usize, usize) { with(|g| (g.pics.len(), g.pics.values().map(|t| { let n = (t.w * t.h) as usize * 4; if t.full { n + n / 3 } else { n } }).sum())).unwrap_or_default() }
/// The largest of them: width, height, whether with smaller copies.
pub fn largest(n: usize) -> Vec<(i32, i32, bool)> { with(|g| { let mut v: Vec<_> = g.pics.values().map(|t| (t.w, t.h, t.full)).collect(); v.sort_by_key(|t| -t.0 * t.1); v.truncate(n); v }).unwrap_or_default() }
/// The pixels of a picture that lives on the card.
pub(crate) fn fetch(i: &Image) -> bool {
    with(|g| {
        let Some(t) = g.pics.get_mut(&i.id) else { return false }; if !g.a.target(t) { return false; } let px = unsafe { i.px_mut() }; if px.len() < (t.w * t.h) as usize { return false; }
        g.a.read(0, 0, t.w, t.h, RGBA, BYTE, px.as_mut_ptr() as _); if !t.raw { for p in px.iter_mut() { *p = *p & 0xff00ff00 | (*p & 255) << 16 | *p >> 16 & 255; } } if i.opaque { for p in px.iter_mut() { *p |= 0xff000000; } } true
    }).unwrap_or(false)
}
/// A picture of the card onto the surface that is current (a window of somebody else's system), whose rows count from below.
/// `at`: from which row of the picture on it is taken.
pub fn present(src: &Image, at: i32, w: i32, h: i32) -> bool {
    with(|g| { let Some(t) = g.pics.get_mut(&src.id) else { return false }; if !g.a.target(t) { return false; } g.a.bind_fbo(0x8CA8, t.fbo); g.a.bind_fbo(0x8CA9, 0); g.a.disable(SCISSOR); g.a.blit(0, at, w.min(t.w), at + h, 0, h, w.min(t.w), 0, 0x4000, 0x2600); g.a.bind_fbo(FBO, 0); true }).unwrap_or(false)
}
/// Somebody else draws on a picture of the card. (He lets go again of what he binds.)
pub fn onto(i: &Image, f: impl FnOnce()) -> bool { with(|g| { if !g.aim(i) { return false; } g.a.disable(BLEND); g.a.disable(SCISSOR); g.a.active(0x84C0); f(); g.a.bind_vao(0); g.a.bind_fbo(FBO, 0); true }).unwrap_or(false) }
/// Draw a list just so, everything of it within `r`; what was there stays below.
pub fn paint(dst: &Image, l: &List, r: &Region) -> bool {
    with(|g| { g.begin(); if !g.aim(dst) { return false; } let r = r.clip(&dst.rect()); g.items(&l.items, &r, &HashMap::new()); g.flush(); g.a.bind_fbo(FBO, 0); true }).unwrap_or(false)
}
/// Which way light is changed (see `LIGHT`): ours to that of a screen with HDR, whose white is so bright; a film's to ours; not at all.
#[derive(Clone, Copy, PartialEq, Debug)] pub enum Light { Up(f32), Down(f32), Same }
/// A picture onto another one, with its light changed. `to`: where, and how large; around it is black, unless it is laid `over` what is there.
pub fn light(dst: &Image, src: &Arc<Image>, to: crate::geom::Rect, r: &Region, how: Light, over: bool) -> bool {
    with(|g| {
        g.begin(); let Some((id, _)) = g.pic(src, 1.0) else { return false }; if !g.aim(dst) { g.a.bind_fbo(FBO, 0); return false; } let a = &g.a; let k = &g.light; a.active(0x84C0); a.bind_tex(TEX, id); a.bind_vao(g.bare); a.use_prog(k.id); a.uni_i(k.u[1], 0); a.uni_4f(k.u[0], to.x, to.y, to.w, to.h);
        let (w, l) = match how { Light::Up(l) => (1.0, l), Light::Down(l) => (2.0, l), Light::Same => (3.0, 1.0) }; a.uni_4f(k.u[2], w, l.max(1.0), if over { 0.0 } else { 1.0 }, 0.0); if over { a.enable(BLEND); } else { a.disable(BLEND); } a.enable(SCISSOR);
        for r in &r.0 { let r = r.and(&dst.rect()); if r.is_empty() { continue; } a.scissor(r.x0, r.y0, r.w(), r.h()); a.draw(4, 0, 3); } a.disable(SCISSOR); a.bind_fbo(FBO, 0); dst.set_place(FAR); true
    }).unwrap_or(false)
}
/// The card works in tiles, as those of phones do (see `Gl::tiled`).
pub fn tiles(on: bool) { with(|g| g.tiles = on); }
pub(crate) fn tiled() -> bool { with(|g| g.tiles).unwrap_or(false) }
/// Straight onto the surface that is current (`Renderer::show`): everything on it is drawn.
pub(crate) fn out(l: &List, w: i32, h: i32, below: &mut HashMap<u64, crate::render::Below>) -> bool {
    with(|g| { g.begin(); g.lows(l, (w, h), below); g.wets(l, (w, h), below); let n = g.scenes(l, (w, h), below); g.up = Some(h); g.a.bind_fbo(FBO, 0); g.size = (w, h); g.at = [1.0, -1.0, 0.0, h as f32]; g.little = false; g.a.viewport(0, 0, w, h); g.a.disable(SCISSOR); g.a.clear_color(0.0, 0.0, 0.0, 0.0); g.a.clear(0x4000); let all = Region(vec![irect(0, 0, w, h)]); let from = n.map_or(0, |n| { g.ring(&l.items[n].op, &all, h as f32); n + 1 }); g.items(&l.items[from..], &all, below); g.flush(); true }).unwrap_or(false)
}
/// What `Renderer::draw` does, once it is known where: `c`.
pub(crate) fn draw(l: &List, dst: &Image, c: &Region, below: &mut HashMap<u64, crate::render::Below>, clear: bool) -> bool {
    with(|g| {
        g.begin(); let mut two = None; if g.tiles { g.lows(l, (dst.w, dst.h), below); g.wets(l, (dst.w, dst.h), below); two = g.scenes(l, (dst.w, dst.h), below); } if !g.aim(dst) { return false; } let n = l.items.len();
        if clear { g.a.enable(SCISSOR); g.a.clear_color(0.0, 0.0, 0.0, 0.0); for r in &c.0 { g.a.scissor(r.x0, r.y0, r.w(), r.h()); g.a.clear(0x4000); } g.a.disable(SCISSOR); }
        let glass = |b: &HashMap<u64, crate::render::Below>, i: usize| matches!(&l.items[i].op, Op::Glass { id, .. } if b.get(id).is_some_and(|b| b.new)); let mut from = 0;
        if g.tiles { let at = two.map_or(0, |n| { g.ring(&l.items[n].op, c, 0.0); n + 1 }); g.items(&l.items[at..], c, below); g.flush(); from = n; }
        while from < n {
            if glass(below, from) { if let Op::Glass { id, .. } = &l.items[from].op { g.take(dst, below.get_mut(id).unwrap(), c); g.aim(dst); } }
            let to = (from + 1..n).find(|i| glass(below, *i)).unwrap_or(n); g.items(&l.items[from..to], c, below); g.flush(); from = to;
        }
        g.a.bind_fbo(FBO, 0); dst.set_place(FAR); true
    }).unwrap_or(false)
}

/// How much smaller the picture is from which glass takes its light on a card that works in tiles.
const LOW: i32 = 4;
/// The weights of a blur: two dots are read at once, between them.
fn taps(sg: f32) -> Vec<f32> { let sg = sg.max(0.01); let n = ((sg * 3.0).ceil() as i32).clamp(1, 44); let g = |i: i32| (-(i * i) as f32 / (2.0 * sg * sg)).exp(); let all = g(0) + 2.0 * (1..=n).map(g).sum::<f32>(); let mut tap = vec![0.0, g(0) / all]; let mut i = 1; while i <= n { let (p, q) = (g(i), if i < n { g(i + 1) } else { 0.0 }); let s = p + q; if s > 0.0 { tap.extend([(i as f32 * p + (i + 1) as f32 * q) / s, s / all]); } i += 2; } tap }
/// Where a mask lies on its page, up to the middle of its empty edge: whoever
/// reads beyond that gets something of a neighbour (specks beside the letters).
fn own(m: &Mask, x: i32, y: i32) -> Shape { Shape::rect(rect(x as f32 - 0.5, y as f32 - 0.5, m.w as f32 + 1.0, m.h as f32 + 1.0)) }
fn more(c: u32) -> f32 { crate::pixels::lift(c) as f32 / 256.0 }
fn sign_of(i: &Ink, sign: bool) -> f32 { match i { Ink::One(c) if sign => more(*c), _ => 0.0 } }
fn four(c: u32) -> [f32; 4] { let q = |s: u32| (c >> s & 255) as f32 / 255.0; [q(16), q(8), q(0), q(24)] }
/// `b` without `hole`, in up to four pieces.
fn around(b: &IRect, hole: IRect) -> [IRect; 4] { let h = hole.and(b); let no = IRect::default(); if h.is_empty() || h.area() < 4096 { return [*b, no, no, no]; } [irect(b.x0, b.y0, b.x1, h.y0), irect(b.x0, h.y1, b.x1, b.y1), irect(b.x0, h.y0, h.x0, h.y1), irect(h.x1, h.y0, b.x1, h.y1)] }

impl Gl {
    fn begin(&mut self) {
        self.calls = 0; self.frame = self.frame.wrapping_add(1); for i in std::mem::take(&mut *LOST.lock().unwrap()) { self.pics.remove(&i); }
        for (r, t, f) in std::mem::take(&mut *DEAD.lock().unwrap()) { if r != self.round { continue; } if f != 0 { self.a.del_fbo(1, &f); } self.a.del_tex(1, &t); }
        let now = self.frame; self.big.retain(|b| now.wrapping_sub(b.1.seen) < 90);
        for mut t in std::mem::take(&mut *LEFT.lock().unwrap()) { if t.round == self.round { t.seen = now; self.spare.push(t); } } self.spare.retain(|t| now.wrapping_sub(t.seen) < 240);
    }
    /// Memory for glass.
    fn room(&mut self, w: i32, h: i32) -> Tex { match self.spare.iter().position(|t| (t.w, t.h) == (w, h)) { Some(i) => self.spare.swap_remove(i), None => self.a.tex(w, h, 2, false) } }
    /// From now on everything goes to this picture.
    fn aim(&mut self, dst: &Image) -> bool {
        if !self.pics.contains_key(&dst.id) { let keep = dst.place() == HERE && dst.shown(); let t = self.a.tex(dst.w, dst.h, 0, true); self.pics.insert(dst.id, t); dst.used(); if keep { /* (what the processor drew before) */ let mut t = self.pics.remove(&dst.id).unwrap(); self.load(dst, &mut t, &Region(vec![dst.rect()])); self.pics.insert(dst.id, t); } }
        let t = self.pics.get_mut(&dst.id).unwrap(); if t.mips == 2 { t.mips = 1; } if !self.a.target(t) { return false; } self.size = (t.w, t.h); self.at = [1.0, 1.0, 0.0, 0.0]; self.little = false; self.a.viewport(0, 0, t.w, t.h); true
    }
    fn load(&mut self, i: &Image, t: &mut Tex, r: &Region) {
        self.a.active(0x84C0); self.a.bind_tex(TEX, t.id); self.a.pixel_store(0x0CF2, i.w); let px = i.px();
        // red and blue have changed places in our memory; the card turns them back when it reads
        for (k, v) in [(0x8E42, 0x1905), (0x8E43, 0x1904), (0x8E44, 0x1903), (0x8E45, if i.opaque { 1 } else { 0x1906 })] { self.a.tex_param(TEX, k, v); }
        for r in &r.0 { let r = r.and(&i.rect()); if r.is_empty() { continue; } self.a.tex_sub(TEX, 0, r.x0, r.y0, r.w(), r.h(), RGBA, BYTE, px[(r.y0 * i.w + r.x0) as usize..].as_ptr() as _); } self.a.pixel_store(0x0CF2, 0); t.raw = true; if t.mips == 2 { t.mips = 1; }
    }
    /// A picture ready to be read; its number and which of its sizes.
    fn pic(&mut self, i: &Arc<Image>, k: f32) -> Option<(u32, f32)> {
        if i.w > self.most || i.h > self.most { return None; }
        let mut t = match self.pics.remove(&i.id) { Some(t) => t, None => { if i.place() != HERE { return None; } let t = self.a.tex(i.w, i.h, 0, true); i.used(); let mut t = t; i.news(); self.load(i, &mut t, &Region(vec![i.rect()])); t } };
        if i.place() == HERE { if let Some(n) = i.news() { self.load(i, &mut t, &n); } }
        let mut lod = 0.0; if k < 0.75 && i.w >= 4 && i.h >= 4 {
            let n = ((1.0 / k).log2() + 0.15).floor(); if t.mips == 0 { lod = -(1.0 / k).ceil().clamp(1.0, 6.0); } else if n > 0.0 { lod = n; if t.mips == 1 {
                self.a.active(0x84C0); self.a.bind_tex(TEX, t.id);
                // (it is another piece of memory from now on: what drew on the old one is made anew)
                if !t.full { let z = 32 - (t.w.max(t.h) as u32).leading_zeros() as i32; self.a.tex_param(TEX, 0x813D, z - 1); self.a.tex_param(TEX, 0x2801, 0x2701); t.full = true; if t.fbo != 0 { self.a.del_fbo(1, &t.fbo); t.fbo = 0; } }
                self.a.mipmap(TEX); t.mips = 2; } }
        }
        t.seen = self.frame; let id = t.id; self.pics.insert(i.id, t); Some((id, lod))
    }
    /// Coverage of letters and drawings: where it lies on which page.
    fn mask(&mut self, m: &Arc<Mask>, stays: bool) -> Option<(u32, i32, i32)> {
        let key = Arc::as_ptr(m) as usize; let (w, h) = (m.w, m.h); if w <= 0 || h <= 0 || m.a.len() < (w * h) as usize { return None; }
        if stays { if let Some(q) = self.fixed.at.get(&key) { return Some((self.fixed.t.id, q.0, q.1)); } }
        if w > 700 || h > 500 {
            if let Some(b) = self.big.iter_mut().find(|b| b.0 == key) { b.1.seen = self.frame; return Some((b.1.id, 1, 1)); }
            self.a.active(0x84C1); let mut t = self.a.tex(w + 2, h + 2, 1, false); t.seen = self.frame; let mut p = Page { t, x: 0, y: 0, row: 0, at: HashMap::new(), a: vec![0; ((w + 2) * (h + 2)) as usize], new: IRect::default() };
            for r in 0..h { p.a[((r + 1) * (w + 2) + 1) as usize..][..w as usize].copy_from_slice(&m.a[(r * w) as usize..][..w as usize]); } p.new = irect(0, 0, w + 2, h + 2); p.send(&self.a); let t = p.t; let id = t.id; self.big.push((key, t, m.clone())); return Some((id, 1, 1));
        }
        for _ in 0..2 {
            let p = if stays { &mut self.fixed } else { &mut self.brief }; if let Some((x, y)) = p.put(m) { if stays { p.at.insert(key, (x, y, m.clone())); } return Some((p.t.id, x, y)); }
            self.flush(); let p = if stays { &mut self.fixed } else { &mut self.brief }; p.x = 0; p.y = 0; p.row = 0; p.at.clear();
        } None
    }
    fn ink(&mut self, i: &Ink) -> ([f32; 4], f32, f32) {
        match i {
            Ink::One(c) => (four(*c), 0.0, 0.0),
            Ink::Grad(g) => {
                let row = match self.rows.get(&g.h) { Some(r) => *r, None => { if self.rows.len() >= 256 { self.flush(); self.rows.clear(); } let r = self.rows.len() as i32; self.rows.insert(g.h, r); let px: Vec<f32> = g.lut.iter().flatten().map(|v| v / 255.0).collect(); self.a.active(0x84C2); self.a.bind_tex(TEX, self.lut.id); self.a.tex_sub(TEX, 0, 0, r, 256, 1, RGBA, 0x1406, px.as_ptr() as _); r } } as f32;
                match g.kind { Kind::Linear(a, b, c) => ([a, b, c, 0.0], 1.0, row), Kind::Radial(a, b, c, d) => ([a, b, c, d], 2.0, row), Kind::Conic(a, b, c) => ([a, b, c, 0.0], 3.0, row) }
            }
        }
    }
    /// This picture or this page from now on; what waits for another one is drawn first.
    fn bind(&mut self, unit: usize, t: u32) { if self.on[unit] != t { if self.on[unit] != 0 { self.flush(); } self.on[unit] = t; } }
    #[allow(clippy::too_many_arguments)]
    fn put(&mut self, b: &IRect, s: Option<&Shape>, clip: Option<&Shape>, two: Option<&Shape>, p: [f32; 4], m: [f32; 4], k: [f32; 4]) {
        if b.is_empty() { return; } let v = &mut self.v; v.extend([b.x0 as f32, b.y0 as f32, b.x1 as f32, b.y1 as f32]); for s in [s, clip, two] { match s { Some(s) => { v.extend(s.r.arr()); v.extend(s.rad); } None => v.extend([0.0; 8]) } } v.extend(p); v.extend(m); v.extend(k);
    }
    /// Something that may be large: its inside goes the short way, its edges the long one.
    #[allow(clippy::too_many_arguments)]
    fn broad(&mut self, b: &IRect, s: &Shape, q: Option<&Shape>, t: u32, p: [f32; 4], m: [f32; 4], k: [f32; 4]) {
        let mut i = s.solid().and(b); if let Some(q) = q { i = i.and(&q.solid()); } let edges = if self.little || self.bent.is_some() || i.is_empty() || i.area() < 50_000 { [*b, IRect::default(), IRect::default(), IRect::default()] } else {
            self.flush(); self.on[0] = t; self.put(&i, None, None, None, p, m, k); let solid = match k[0] as i32 { 3 => k[1] == 2.0 && k[3] > 0.998, 5 => k[3] > 0.998, _ => k[1] == 0.0 && p[3] > 0.998 }; self.flush_as(true, solid); [irect(b.x0, b.y0, b.x1, i.y0), irect(b.x0, i.y1, b.x1, b.y1), irect(b.x0, i.y0, i.x0, i.y1), irect(i.x1, i.y0, b.x1, i.y1)] };
        for e in edges { if !e.is_empty() { if t != 0 { self.bind(0, t); } self.put(&e, Some(s), q, None, p, m, k); } }
    }
    fn items(&mut self, items: &[Item], c: &Region, below: &HashMap<u64, crate::render::Below>) {
        for r in &c.0 {
            let start = items.iter().rposition(|i| i.wet == self.wet && crate::render::hides(i, r)).unwrap_or(0);
            for i in &items[start..] { if i.wet != self.wet { continue; }
                let b = i.b.and(r); if b.is_empty() { continue; } let q = i.round.as_deref(); const NO: [f32; 4] = [0.0; 4];
                if self.bent.as_ref().map(Arc::as_ptr) != i.bend.as_ref().map(Arc::as_ptr) { self.flush(); self.bent = i.bend.clone(); } let bent = i.bend.as_deref(); let seen = |b: IRect| bent.map_or(b, |e| e.out(&b)); let hole = |h: IRect| if bent.is_some() { IRect::default() } else { h };
                match &i.op {
                    Op::Fill(s, ink) => { let (p, k, row) = self.ink(ink); let k4 = [0.0, k, row, 0.0]; if k > 2.5 { self.put(&b, Some(s), q, None, p, NO, k4); } else { self.broad(&b, s, q, 0, p, NO, k4); } }
                    Op::Ring(s, n, ink) => { let (p, k, row) = self.ink(ink); for b in around(&b, hole(n.solid())) { self.put(&b, Some(s), q, Some(n), p, NO, [1.0, k, row, 0.0]); } }
                    Op::Shadow { s, sg, c, cut, .. } => { let hole = cut.as_ref().map_or(IRect::default(), |c| c.solid()); for b in around(&b, if bent.is_some() { IRect::default() } else { hole }) { self.put(&b, Some(s), q, cut.as_ref(), four(*c), [*sg, s.rad[0], 0.0, 0.0], [2.0, 0.0, 0.0, 0.0]); } }
                    Op::Pic { i: pic, s, m, k, a, tint, whole } => { let Some((t, lod)) = self.pic(pic, if *whole { 1.0 } else { *k }) else { continue }; let kind = if tint.is_some() { 1.0 } else if pic.opaque { 2.0 } else { 0.0 }; let k4 = [3.0, kind, lod, *a as f32 / 255.0]; if tint.is_some() || lod < 0.0 || m[0] > 1.001 { self.bind(0, t); self.put(&b, Some(s), q, None, tint.map_or(NO, four), *m, k4); } else { self.broad(&b, s, q, t, NO, *m, k4); } }
                    Op::Text { run, x, y, inks, free } => for g in &run.glyphs {
                        if let Some(f) = free {
                            let w = g.m.rect().shift(g.x, g.y); let to = rect(f[0] + w.x0 as f32 * f[2], f[1] + w.y0 as f32 * f[2], w.w() as f32 * f[2], w.h() as f32 * f[2]); let b = seen(to.out().grow(1)).and(&b); if b.is_empty() { continue; } let z = 1.0 / f[2];
                            match &g.pic {
                                Some(i) => { let Some((t, _)) = self.pic(i, 1.0) else { continue }; self.bind(0, t); let s = Shape::rect(to); let a = inks.first().map_or(255, |c| c >> 24) as f32 / 255.0; self.put(&b, Some(&s), q, None, NO, [z, -to.x * z, z, -to.y * z], [3.0, 0.0, 0.0, a]); }
                                None => { let Some((t, mx, my)) = self.mask(&g.m, true) else { continue }; self.bind(1, t); let c = *inks.get(g.ink as usize).or(inks.first()).unwrap_or(&0); self.put(&b, Some(&own(&g.m, mx, my)), q, None, four(c), [mx as f32 - to.x * z, my as f32 - to.y * z, z, more(c)], [4.0, 0.0, 0.0, 1.0]); }
                            } continue;
                        }
                        let w = g.m.rect().shift(x + g.x, y + g.y); let b = seen(w).and(&b); if b.is_empty() { continue; }
                        match &g.pic {
                            Some(i) => { let Some((t, _)) = self.pic(i, 1.0) else { continue }; self.bind(0, t); let s = Shape::rect(rect(w.x0 as f32, w.y0 as f32, w.w() as f32, w.h() as f32)); let a = inks.first().map_or(255, |c| c >> 24) as f32 / 255.0; self.put(&b, Some(&s), q, None, NO, [1.0, -w.x0 as f32, 1.0, -w.y0 as f32], [3.0, 0.0, 0.0, a]); }
                            None => { let Some((t, mx, my)) = self.mask(&g.m, true) else { continue }; self.bind(1, t); let c = *inks.get(g.ink as usize).or(inks.first()).unwrap_or(&0); self.put(&b, None, q, None, four(c), [(mx - w.x0) as f32, (my - w.y0) as f32, 0.0, more(c)], [4.0, 0.0, 0.0, 0.0]); }
                        }
                    },
                    Op::Mask { m, ink, free: Some(f), sign, .. } => { let r = m.rect(); let z = 1.0 / f[2]; let (p, k, row) = self.ink(ink); let Some((t, mx, my)) = self.mask(m, Arc::strong_count(m) > 1) else { continue }; self.bind(1, t); self.put(&b, Some(&own(m, mx, my)), q, None, p, [mx as f32 - (f[0] + r.x0 as f32 * f[2]) * z, my as f32 - (f[1] + r.y0 as f32 * f[2]) * z, z, sign_of(ink, *sign)], [4.0, k, row, 1.0]); }
                    Op::Mask { m, x, y, ink, sign, .. } => { let w = m.rect().shift(*x, *y); let (p, k, row) = self.ink(ink); let Some((t, mx, my)) = self.mask(m, Arc::strong_count(m) > 1) else { continue }; self.bind(1, t); self.put(&b, None, q, None, p, [(mx - w.x0) as f32, (my - w.y0) as f32, 0.0, sign_of(ink, *sign)], [4.0, k, row, 0.0]); }
                    Op::Wave { .. } => {} Op::Pour(p) => self.cut(i, p, &b),
                    Op::Keep(s, ink) => { self.flush(); let (p, k, row) = self.ink(ink); self.put(&b, Some(s), q, None, p, NO, [0.0, k, row, 0.0]); self.a.blend_func(0, 0x0302); self.flush(); self.a.blend_func(1, 0x0303); }
                    Op::Glass { s, id, a, cut, .. } => { let Some(g) = below.get(id) else { continue }; let Some(u) = &g.far else { continue }; let t = u.out.id; let mut off = NO; let mut lens = 0.0; if cut.is_none() { self.broad(&b, s, q, t, NO, [1.0 / g.f as f32, g.x as f32, g.y as f32, 0.0], [5.0, 0.0, 0.0, *a as f32 / 255.0]); continue; } if let Some((m, dx, dy, l)) = cut { let Some((t, mx, my)) = self.mask(m, false) else { continue }; self.bind(1, t); off = [(mx - m.x - dx) as f32, (my - m.y - dy) as f32, 1.0, 0.0]; lens = *l; } self.bind(0, t); self.put(&b, Some(s), q, None, off, [1.0 / g.f as f32, g.x as f32, g.y as f32, lens], [5.0, 0.0, 0.0, *a as f32 / 255.0]); }
                }
            }
        }
        if self.bent.is_some() { self.flush(); self.bent = None; }
    }
    fn flush(&mut self) { self.flush_as(false, false) }
    /// `wide`: by the short program; `solid`: nothing below shines through.
    fn flush_as(&mut self, wide: bool, solid: bool) {
        if self.v.is_empty() { return; } self.fixed.send(&self.a); self.brief.send(&self.a); let a = &self.a; let k = if wide { &self.wide } else { &self.many }; a.use_prog(k.id); a.uni_2f(k.u[0], self.size.0 as f32, self.size.1 as f32); a.uni_4f(k.u[4], self.at[0], self.at[1], self.at[2], self.at[3]); if !wide { let m = self.bent.as_ref().map_or([0.0; 9], |e| e.back); let mut v = [0.0; 12]; v[..9].copy_from_slice(&m); v[10] = self.bent.is_some() as u8 as f32; a.uni_2fv(k.u[5], 6, v.as_ptr()); } for (u, t) in [(0, self.on[0]), (1, self.on[1]), (2, self.lut.id)] { a.active(0x84C0 + u); a.bind_tex(TEX, if t == 0 { self.lut.id } else { t }); }
        a.bind_vao(self.vao); a.bind_buf(ARR, self.buf); a.buf_data(ARR, (self.v.len() * 4) as isize, self.v.as_ptr() as _, 0x88E0); if solid { a.disable(BLEND); } else { a.enable(BLEND); } a.draw_many(5, 0, 4, (self.v.len() / 40) as i32); self.v.clear(); self.on = [0; 2]; self.calls += 1;
    }
    /// A card that works in tiles keeps a few of them in quick memory of its own and has to carry the whole picture out and in again
    /// whenever somebody reads what was drawn so far: on a phone one piece of glass took as long as everything else together. So what
    /// lies behind glass is drawn a second time, a sixteenth as large, with the light taken from there as it goes; and the picture itself
    /// is drawn afterwards in one go.
    fn lows(&mut self, l: &List, size: (i32, i32), below: &mut HashMap<u64, crate::render::Below>) {
        let new = |i: &Item, below: &HashMap<u64, crate::render::Below>| matches!(&i.op, Op::Glass { id, .. } if below.get(id).is_some_and(|b| b.new)); let Some(last) = l.items.iter().rposition(|i| new(i, below)) else { return };
        let mut far = IRect::default(); for b in below.values().filter(|b| b.new) { far = far.or(&irect(b.x * b.f, b.y * b.f, (b.x + b.w as i32) * b.f, (b.y + b.h as i32) * b.f)); } let far = far.and(&irect(0, 0, size.0, size.1)); if far.is_empty() { return; }
        let (w, h) = ((size.0 + LOW - 1) / LOW, (size.1 + LOW - 1) / LOW); let mut low = match self.low.take().filter(|t| (t.w, t.h) == (w, h) && t.round == self.round) { Some(t) => t, None => self.a.tex(w, h, 0, false) }; let all = Region(vec![far]);
        let part = irect(far.x0 / LOW, far.y0 / LOW, (far.x1 + LOW - 1) / LOW, (far.y1 + LOW - 1) / LOW); self.aim_low(&mut low, part); self.a.clear_color(0.0, 0.0, 0.0, 0.0); self.a.clear(0x4000); let mut from = 0;
        for n in 0..=last { if !new(&l.items[n], below) { continue; } self.items(&l.items[from..n], &all, below); self.flush(); if let Op::Glass { id, .. } = &l.items[n].op { let mut b = below.remove(id).unwrap(); self.take_low(low.id, &mut b); below.insert(*id, b); } self.aim_low(&mut low, part); from = n; }
        self.a.disable(SCISSOR); self.little = false; self.low = Some(low);
    }
    fn aim_low(&mut self, t: &mut Tex, r: IRect) { let z = LOW as f32; self.a.target(t); self.size = (t.w * LOW, t.h * LOW); self.at = [z, z, 0.0, 0.0]; self.little = true; self.a.viewport(0, 0, t.w, t.h); self.a.enable(SCISSOR); self.a.scissor(r.x0, r.y0, r.w(), r.h()); }
    /// The light for one piece, from the small picture.
    fn take_low(&mut self, from: u32, b: &mut crate::render::Below) {
        let (w, h) = (b.w as i32, b.h as i32); let f = (b.f / LOW).max(1); if b.far.as_ref().is_none_or(|u| u.out.round != self.round || u.out.w != w || u.out.h != h) { b.far = Some(Under { raw: self.room(w, h), side: self.room(w, h), out: self.room(w, h) }); } let u = b.far.as_mut().unwrap(); let a = &self.a;
        a.active(0x84C0); a.disable(BLEND); a.disable(SCISSOR); a.bind_vao(self.bare); a.viewport(0, 0, w, h);
        a.target(&mut u.raw); a.bind_tex(TEX, from); a.use_prog(self.down.id); a.uni_i(self.down.u[1], 0); a.uni_4f(self.down.u[0], f as f32, b.x as f32, b.y as f32, 0.0); a.draw(4, 0, 3);
        let tap = taps(b.look.blur / b.f as f32); let k = &self.blur; a.use_prog(k.id); a.uni_i(k.u[1], 0); a.uni_2fv(k.u[2], (tap.len() / 2) as i32, tap.as_ptr()); a.uni_i(k.u[3], (tap.len() / 2) as i32); let l = b.look; let t = l.tint.0;
        a.target(&mut u.side); a.bind_tex(TEX, u.raw.id); a.uni_2f(k.u[0], 1.0, 0.0); a.uni_4f(k.u[4], 0.0, 0.0, 0.0, 0.0); a.draw(4, 0, 3);
        a.target(&mut u.out); a.bind_tex(TEX, u.side.id); a.uni_2f(k.u[0], 0.0, 1.0); a.uni_4f(k.u[4], 1.0, l.sat, l.gain, 0.0); a.uni_4f(k.u[5], t[0], t[1], t[2], t[3]); a.draw(4, 0, 3); self.calls += 3;
    }
    /// The two pictures of a `Wave`, each on its own. Where the wave is in the list comes back.
    fn scenes(&mut self, l: &List, size: (i32, i32), below: &HashMap<u64, crate::render::Below>) -> Option<usize> {
        let Some((n, from)) = l.items.iter().enumerate().find_map(|(n, i)| if let Op::Wave { from, .. } = &i.op { Some((n, (*from).min(n))) } else { None }) else { self.two = None; return None };
        let (w, h) = size; let mut two = match self.two.take().filter(|t| (t[0].w, t[0].h) == size && t[0].round == self.round) { Some(t) => t, None => [self.a.tex(w, h, 0, false), self.a.tex(w, h, 0, false)] }; let all = Region(vec![irect(0, 0, w, h)]);
        for (t, part) in two.iter_mut().zip([&l.items[..from], &l.items[from..n]]) { self.a.target(t); self.size = size; self.at = [1.0, 1.0, 0.0, 0.0]; self.little = false; self.a.viewport(0, 0, w, h); self.a.disable(SCISSOR); self.a.clear_color(0.0, 0.0, 0.0, 0.0); self.a.clear(0x4000); self.items(part, &all, below); self.flush(); }
        self.two = Some(two); Some(n)
    }
    /// The sheets that drops are cut from, each in a picture of its own that is as large as the sheet.
    fn wets(&mut self, l: &List, size: (i32, i32), below: &HashMap<u64, crate::render::Below>) {
        self.cuts.clear(); self.up = None; let mut from = 0; for (n, i) in l.items.iter().enumerate() {
            let Op::Pour(p) = &i.op else { continue }; let part = from..n; from = n + 1; let b = p.sheet.out().and(&irect(0, 0, size.0, size.1)); if b.is_empty() { continue; } let (w, h) = (b.w(), b.h()); let k = self.cuts.len();
            if self.sheets.get(k).is_none_or(|t| (t.w, t.h) != (w, h) || t.round != self.round) { let t = self.a.tex(w, h, 0, true); self.a.tex_param(TEX, 0x2801, 0x2701); if k < self.sheets.len() { self.sheets[k] = t; } else { self.sheets.push(t); } }
            let mut t = self.sheets.swap_remove(k); self.a.active(0x84C0); self.a.bind_tex(TEX, t.id); self.a.target(&mut t); self.size = size; self.at = [1.0, 1.0, b.x0 as f32, b.y0 as f32]; self.little = false; self.a.viewport(-b.x0, -b.y0, size.0, size.1); self.a.disable(SCISSOR); self.a.clear_color(0.0, 0.0, 0.0, 0.0); self.a.clear(0x4000);
            self.wet = true; self.items(&l.items[part], &Region(vec![b]), below); self.flush(); self.wet = false; self.a.active(0x84C0); self.a.bind_tex(TEX, t.id); self.a.tex_param(TEX, 0x813D, if p.blur > 0.5 { 5 } else { 0 }); if p.blur > 0.5 { self.a.mipmap(TEX); } self.sheets.push(t); let last = self.sheets.len() - 1; self.sheets.swap(k, last); self.cuts.push((i as *const Item as usize, k));
        }
    }
    fn cut(&mut self, i: &Item, p: &crate::list::Pour, b: &IRect) {
        if self.little { return; } let Some(t) = self.cuts.iter().find(|c| c.0 == i as *const Item as usize).map(|c| &self.sheets[c.1]) else { return }; let id = t.id; let (tw, th) = (t.w as f32, t.h as f32); self.flush();
        let (a, k) = (&self.a, &self.pour); let s = p.sheet.out(); let px = 0.75f32.max(self.size.0 as f32 / 1100.0); let h = |r: &Rect| [r.w / 2.0, r.h / 2.0];
        let v: [[f32; 2]; 13] = [[p.body.cx(), p.body.cy()], h(&p.body), [p.rad[0], p.rad[1]], [p.rad[2], p.rad[3]], [p.turn.cos(), p.turn.sin()], [p.with.cx(), p.with.cy()], h(&p.with), [p.with_rad, p.melt], [p.lens, p.edge], [p.blur, p.rim], [p.wobble, p.shade[0]], [p.shade[1], px], [p.shade[2], 0.0]];
        a.active(0x84C0); a.bind_tex(TEX, id); a.bind_vao(self.bare); a.use_prog(k.id); a.uni_i(k.u[1], 0); a.uni_4f(k.u[0], self.size.0 as f32, self.size.1 as f32, self.up.is_some() as u8 as f32, p.a); a.uni_4f(k.u[2], s.x0.max(0) as f32, s.y0.max(0) as f32, tw, th); a.uni_2fv(k.u[3], 13, v.as_ptr() as _);
        a.enable(BLEND); a.enable(SCISSOR); a.scissor(b.x0, self.up.map_or(b.y0, |h| h - b.y1), b.w(), b.h()); a.draw(4, 0, 3); a.disable(SCISSOR); self.on = [0; 2]; self.calls += 1;
    }
    /// Both as they are seen through the water. `turned`: how high the surface is if its rows count from below.
    fn ring(&mut self, op: &Op, c: &Region, turned: f32) {
        let (Op::Wave { w, .. }, Some([x, y])) = (op, &self.two) else { return }; let (a, k) = (&self.a, &self.wave); a.active(0x84C1); a.bind_tex(TEX, y.id); a.active(0x84C0); a.bind_tex(TEX, x.id); a.bind_vao(self.bare); a.use_prog(k.id); a.uni_i(k.u[1], 0); a.uni_i(k.u[2], 1);
        a.uni_4f(k.u[0], self.size.0 as f32, self.size.1 as f32, (turned > 0.0) as u8 as f32, 0.0); a.uni_4f(k.u[3], w.x, w.y, w.r, w.w); a.uni_4f(k.u[4], w.push, w.light, 0.0, 0.0); a.disable(BLEND); a.enable(SCISSOR);
        for r in &c.0 { let r = r.and(&irect(0, 0, self.size.0, self.size.1)); if r.is_empty() { continue; } a.scissor(r.x0, if turned > 0.0 { turned as i32 - r.y1 } else { r.y0 }, r.w(), r.h()); a.draw(4, 0, 3); } a.disable(SCISSOR); self.calls += 1;
    }
    /// Take the light that falls on a piece of glass: small, blurred, changed.
    fn take(&mut self, from: &Image, b: &mut crate::render::Below, c: &Region) {
        let (w, h) = (b.w as i32, b.h as i32); let f = b.f; self.a.active(0x84C0);
        if b.far.as_ref().is_none_or(|u| u.out.round != self.round) { let (p, q) = if b.look.matrix().is_some() { (1, 1) } else { (w, h) }; b.far = Some(Under { raw: self.room(p, q), side: self.room(p, q), out: self.room(w, h) }); } let u = b.far.as_mut().unwrap(); let Some(src) = self.pics.get(&from.id) else { return };
        let a = &self.a; a.disable(BLEND); a.enable(SCISSOR); a.bind_vao(self.bare); a.viewport(0, 0, w, h);
        if let Some(m) = b.look.matrix() {
            // (other colours, no blur: straight from the picture, and only what is new)
            let mut tap = vec![0.0; 20]; tap[1] = 1.0; for (i, r) in m.iter().enumerate() { tap[8 + i * 4..12 + i * 4].copy_from_slice(r); } let k = &self.blur; a.use_prog(k.id); a.uni_i(k.u[1], 0); a.uni_2fv(k.u[2], 10, tap.as_ptr()); a.uni_i(k.u[3], 1); a.uni_2f(k.u[0], 0.0, 0.0); a.uni_4f(k.u[4], 2.0, 0.0, 0.0, 0.0);
            a.target(&mut u.out); a.bind_tex(TEX, src.id); for r in &c.0 { let r = r.and(&irect(b.x, b.y, b.x + w, b.y + h)); if r.is_empty() { continue; } a.scissor(r.x0 - b.x, r.y0 - b.y, r.w(), r.h()); a.draw(4, 0, 3); self.calls += 1; } a.disable(SCISSOR); return;
        }
        a.target(&mut u.raw); a.bind_tex(TEX, src.id); a.use_prog(self.down.id); a.uni_i(self.down.u[1], 0); a.uni_4f(self.down.u[0], f as f32, b.x as f32, b.y as f32, 0.0); let mine = irect(b.x * f, b.y * f, (b.x + w) * f, (b.y + h) * f);
        for r in &c.0 { let r = r.and(&mine); if r.is_empty() { continue; } let (x0, y0, x1, y1) = (r.x0 / f - b.x, r.y0 / f - b.y, (r.x1 + f - 1) / f - b.x, (r.y1 + f - 1) / f - b.y); a.scissor(x0, y0, x1 - x0, y1 - y0); a.draw(4, 0, 3); }
        // (only the part that is seen through the glass has to be right)
        let at = irect((b.at.x0 / f - b.x - 1).max(0), (b.at.y0 / f - b.y - 1).max(0), ((b.at.x1 + f - 1) / f - b.x + 1).min(w), ((b.at.y1 + f - 1) / f - b.y + 1).min(h));
        let tap = taps(b.look.blur / f as f32);
        let k = &self.blur; a.use_prog(k.id); a.uni_i(k.u[1], 0); a.uni_2fv(k.u[2], (tap.len() / 2) as i32, tap.as_ptr()); a.uni_i(k.u[3], (tap.len() / 2) as i32); let l = b.look; let t = l.tint.0;
        a.target(&mut u.side); a.bind_tex(TEX, u.raw.id); a.scissor(at.x0, 0, at.w(), h); a.uni_2f(k.u[0], 1.0, 0.0); a.uni_4f(k.u[4], 0.0, 0.0, 0.0, 0.0); a.draw(4, 0, 3);
        a.target(&mut u.out); a.bind_tex(TEX, u.side.id); a.scissor(at.x0, at.y0, at.w(), at.h()); a.uni_2f(k.u[0], 0.0, 1.0); a.uni_4f(k.u[4], 1.0, l.sat, l.gain, 0.0); a.uni_4f(k.u[5], t[0], t[1], t[2], t[3]); a.draw(4, 0, 3);
        a.disable(SCISSOR); self.calls += 3;
    }
}

/// A context without a window, to try all this on a Mac.
#[cfg(target_os = "macos")]
pub fn try_here() -> Result<String, String> {
    #[link(name = "OpenGL", kind = "framework")] unsafe extern "C" { fn CGLChoosePixelFormat(a: *const u32, p: *mut *mut c_void, n: *mut i32) -> i32; fn CGLCreateContext(p: *mut c_void, s: *mut c_void, c: *mut *mut c_void) -> i32; fn CGLSetCurrentContext(c: *mut c_void) -> i32; fn dlsym(h: *mut c_void, n: *const c_char) -> *const c_void; }
    unsafe { let (mut p, mut n, mut c) = (std::ptr::null_mut(), 0, std::ptr::null_mut()); if CGLChoosePixelFormat([99u32, 0x4100, 73, 0].as_ptr(), &mut p, &mut n) != 0 || p.is_null() { return Err("no format".into()); } if CGLCreateContext(p, std::ptr::null_mut(), &mut c) != 0 { return Err("no context".into()); } CGLSetCurrentContext(c); start(&|n| dlsym(-2isize as *mut c_void, n.as_ptr()), false) }
}
#[allow(unused_imports)] use NEAR as _;
#[cfg(all(test, target_os = "macos"))]
mod tests { use super::*;
    /// White of 203 candelas is 0.58 on the PQ curve, and a film goes through a window without other colours.
    #[test] fn light_of_hdr() {
        let Ok(card) = try_here() else { return }; eprintln!("{card}"); let all = |w, h| Region(vec![irect(0, 0, w, h)]); let near = |p: u32, q: [u32; 3], by: u32| (0..3).all(|i| (p >> (16 - 8 * i) & 255).abs_diff(q[i]) <= by);
        let px: Vec<u32> = vec![0xffffffff, 0xff000000, 0xffff0000, 0xff808080, 0xff3060c0, 0xff40ff20, 0xfff0e0d0, 0xff101010]; let i = Image::from(8, 1, px.clone()); let go = |s: &Arc<Image>, how| { let o = Image::elsewhere(8, 1, true); with(|g| { let t = g.a.tex(8, 1, 0, false); g.pics.insert(o.id, t); }); assert!(light(&o, s, rect(0.0, 0.0, 8.0, 1.0), &all(8, 1), how, false)); o };
        let up = go(&i, Light::Up(203.0)); let p = up.px(); assert!(near(p[0], [148; 3], 1), "{:x}", p[0]); assert!(near(p[1], [0; 3], 0)); assert!(near(p[2], [136, 83, 56], 1), "{:x}", p[2]);
        // (there and back: the same, up to where light begins to be pressed together)
        let back = go(&up, Light::Down(203.0)); let q = back.px(); for k in [1, 3, 4, 7] { let w = px[k]; assert!(near(q[k], [w >> 16 & 255, w >> 8 & 255, w & 255], 4), "{:x} became {:x}", w, q[k]); } assert!(q[0] & 255 > 235);
        // 1000 candelas are brighter than white, but not more than there is; and a film that goes to the screen itself stays what it is
        let hot = Image::from(8, 1, vec![0xffc0c0c0; 8]); let d = go(&hot, Light::Down(203.0)); assert!(near(d.px()[0], [252; 3], 5), "{:x}", d.px()[0]); assert_eq!(go(&hot, Light::Same).px()[3], 0xffc0c0c0);
        // the pointer over it: only where it is
        let hand = Image::from(2, 1, vec![0xffffffff, 0]); let o = go(&hot, Light::Same); assert!(light(&o, &hand, rect(3.0, 0.0, 2.0, 1.0), &all(8, 1), Light::Up(203.0), true)); let p = o.px(); assert!(near(p[3], [148; 3], 1) && p[2] == 0xffc0c0c0 && p[4] == 0xffc0c0c0 && p[7] == 0xffc0c0c0, "{:x?}", p); stop();
    }
    /// A ring on water: within it the one picture, around it the other, both as they are; the ring itself is bright.
    #[test] fn a_wave_between_two_pictures() {
        let Ok(_) = try_here() else { return }; tiles(true); let d = hollow(300, 300, false).unwrap(); let mut r = crate::Renderer::fast(); let all = rect(0.0, 0.0, 300.0, 300.0); let red = crate::hex(0xc00000); let blue = crate::hex(0x0000c0);
        let mut go = |far: f32| { let mut c = Rec::fast(300, 300, 1.0); c.fill(all, 0.0, red); let n = c.half().unwrap(); c.fill(all, 0.0, blue); c.wave(n, crate::Wave { x: 150.0, y: 150.0, r: far, w: 12.0, push: 10.0, light: 1.0 }); c.fill(rect(0.0, 0.0, 9.0, 9.0), 0.0, white(1.0)); r.draw(&c.list, &d, &[], true); done(true); assert_eq!(fault(), None); d.px().to_vec() };
        let p = go(80.0); let at = |x: usize, y: usize| p[y * 300 + x]; assert_eq!([at(150, 150), at(150, 15), at(280, 280), at(4, 4)], [0xffc00000, 0xff0000c0, 0xff0000c0, 0xffffffff], "{:x}", at(150, 150)); let c = at(150, 71); assert!(c >> 8 & 255 > 90, "the crest: {c:x}");
        assert_eq!(go(600.0)[150 * 300 + 20], 0xffc00000); assert_eq!(go(-60.0)[150 * 300 + 150], 0xff0000c0); drop(d); tiles(false); stop();
    }
    /// A drop cut from a sheet: what lies on the sheet is seen within it only, two of them melt together, and around it is its shadow.
    #[test] fn a_drop_from_a_sheet() {
        let Ok(_) = try_here() else { return }; tiles(true); let d = hollow(300, 300, false).unwrap(); let mut r = crate::Renderer::fast(); let red = crate::hex(0xc00000); let all = rect(0.0, 0.0, 300.0, 300.0);
        let mut go = |with: Rect, lens: f32, shade: f32| { let mut c = Rec::fast(300, 300, 1.0); c.fill(all, 0.0, white(1.0)); assert!(c.sheet() && !c.sheet()); let sheet = rect(20.0, 20.0, 260.0, 260.0); c.fill(sheet, 0.0, red); c.fill(rect(100.0, 148.0, 100.0, 4.0), 0.0, crate::hex(0x0000c0)); c.pour(crate::Pour { body: rect(100.0, 100.0, 100.0, 100.0), rad: [30.0; 4], turn: 0.0, wobble: 0.0, with, with_rad: 20.0, melt: 30.0, lens, edge: 20.0, blur: 0.0, rim: 0.0, shade: [shade, 8.0, 0.0], a: 1.0, sheet }); c.fill(rect(0.0, 0.0, 9.0, 9.0), 0.0, black(1.0)); r.draw(&c.list, &d, &[], true); done(true); assert_eq!(fault(), None); d.px().to_vec() };
        let none = Rect::default(); let p = go(none, 0.0, 0.0); let at = |p: &[u32], x: usize, y: usize| p[y * 300 + x]; assert_eq!([at(&p, 150, 120), at(&p, 150, 150), at(&p, 102, 102), at(&p, 60, 150), at(&p, 4, 4)], [0xffc00000, 0xff0000c0, 0xffffffff, 0xffffffff, 0xff000000]); assert_eq!(at(&p, 103, 150), 0xff0000c0);
        // (two that are near each other have a neck between them; far apart they have none)
        let p = go(rect(208.0, 130.0, 40.0, 40.0), 0.0, 0.0); assert_eq!([at(&p, 204, 150), at(&p, 228, 140)], [0xffc00000; 2]); let p = go(rect(240.0, 130.0, 40.0, 40.0), 0.0, 0.0); assert_eq!([at(&p, 220, 150), at(&p, 260, 140)], [0xffffffff, 0xffc00000]);
        // the edge bends, and the shadow lies outside
        let p = go(none, 20.0, 0.5); assert_eq!(at(&p, 150, 150), 0xff0000c0); let s = at(&p, 90, 150) & 255; assert!((140..250).contains(&s), "{s}"); drop(d); tiles(false); stop();
    }
    /// A bent sheet: what was straight on it lies between its corners, with what is cut off at its edges, and around it is nothing.
    #[test] fn bends() {
        let Ok(_) = try_here() else { return }; let d = hollow(200, 200, false).unwrap(); let mut r = crate::Renderer::fast(); let mut c = Rec::fast(200, 200, 1.0); c.fluid = true; let all = rect(50.0, 50.0, 100.0, 100.0);
        let pic = Image::from(2, 2, vec![0xffff0000, 0xff00ff00, 0xff0000ff, 0xffffffff]);
        c.with(|c| { c.bend(all, [[20.0, 20.0], [180.0, 20.0], [130.0, 180.0], [70.0, 180.0]]); c.clip_round(all, [20.0; 4]); c.image(&pic, None, all, 0.0, None); c.fill(rect(0.0, 0.0, 60.0, 60.0), 0.0, white(1.0)); }); c.fill(rect(0.0, 190.0, 10.0, 10.0), 0.0, white(1.0));
        r.draw(&c.list, &d, &[], true); done(true); assert_eq!(fault(), None); let p = d.px(); let at = |x: usize, y: usize| p[y * 200 + x];
        // (the upper edge is long, the lower one short; the round corners are cut off)
        assert_eq!([at(45, 30) >> 24, at(155, 30) >> 24, at(100, 178) >> 24], [255; 3]); assert_eq!([at(21, 21), at(179, 21), at(30, 170), at(170, 170), at(10, 100)], [0; 5]); let (a, b) = (at(60, 50), at(140, 50)); assert!(a >> 16 & 255 > 150 && a & 255 < 130, "{a:x}"); assert!(b >> 8 & 255 > 150, "{b:x}"); assert_eq!(at(5, 195), 0xffffffff);
        // folded over there is no sheet, and it is drawn flat
        let mut c = Rec::fast(200, 200, 1.0); c.with(|c| { c.bend(all, [[20.0, 20.0], [180.0, 20.0], [60.0, 90.0], [170.0, 90.0]]); c.fill(all, 0.0, white(1.0)); }); assert!(c.list.items[0].bend.is_none()); drop(d); stop();
    }
}
