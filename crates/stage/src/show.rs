//! The windows on a real screen.
use crate::stage::{Said, Stage, Want};
use gfx::Region;
use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use ui::Theme;
use winit::{application::ApplicationHandler, dpi::{LogicalPosition, LogicalSize, PhysicalSize}, event::*, event_loop::{ActiveEventLoop, ControlFlow, EventLoop, OwnedDisplayHandle}, keyboard::{Key, ModifiersState, NamedKey}, window::{CursorIcon, Fullscreen, ResizeDirection, Window, WindowId}};

type Surface = softbuffer::Surface<OwnedDisplayHandle, Arc<Window>>;
struct Pane { n: u32, w: Arc<Window>, s: Surface, /// what changed in the last pictures, the newest first
    old: Vec<Region>, size: (u32, u32), cursor: ui::Cursor, shown: bool, writes: bool, /// so many pictures more are shown whole
    whole: u8 }
struct Show { s: Stage, cx: softbuffer::Context<OwnedDisplayHandle>, panes: Vec<Pane>, ids: HashMap<WindowId, u32>, last: Instant, still: bool, next: Instant, mods: ModifiersState, clip: Clip, over: Option<Option<String>>, #[cfg(target_os = "macos")] bar: Option<muda::Menu>, seen: bool }
type Clip = std::rc::Rc<std::cell::RefCell<Option<arboard::Clipboard>>>;

pub fn run(path: PathBuf, files: Vec<String>, ours: bool, name: String) -> Result<(), String> {
    #[cfg(target_os = "linux")] crate::near::keys_there()?;
    let mut b = EventLoop::<Said>::with_user_event(); #[cfg(target_os = "macos")] { use winit::platform::macos::EventLoopBuilderExtMacOS; b.with_default_menu(false); } let el = b.build().map_err(|e| format!("no screen: {e}"))?;
    let p = el.create_proxy(); #[cfg(target_os = "macos")] { let p = el.create_proxy(); muda::MenuEvent::set_event_handler(Some(Arc::new(move |e: muda::MenuEvent| { let i = e.id().0.as_str(); let _ = p.send_event(if i == "quit" { Said::Quit } else if let Some(k) = i.strip_prefix("edit:") { Said::Menu(near_edit(k)) } else { Said::Menu(i.parse().unwrap_or(0)) }); }))); }
    let clip: Clip = Default::default(); let c = clip.clone(); let mut s = Stage::new(path, files, ours, name, Theme::default(), move |m| { let _ = p.send_event(m); }); s.clip = Box::new(move || { let mut c = c.borrow_mut(); if c.is_none() { *c = arboard::Clipboard::new().ok(); } c.as_mut().and_then(|c| c.get_text().ok()).unwrap_or_default() });
    let cx = softbuffer::Context::new(el.owned_display_handle()).map_err(|e| format!("no screen: {e}"))?; let now = Instant::now(); let mut a = Show { s, cx, panes: vec![], ids: HashMap::new(), last: now, still: true, next: now, mods: Default::default(), clip, over: None, #[cfg(target_os = "macos")] bar: None, seen: false };
    el.run_app(&mut a).map_err(|e| e.to_string())?; match a.over { Some(Some(e)) => Err(e), _ => Ok(()) }
}
/// Lines of the menu “Edit” come as numbers of their own.
#[cfg(target_os = "macos")]
const EDIT: u32 = 0xf000_0000;
#[cfg(target_os = "macos")]
fn near_edit(k: &str) -> u32 { crate::near::bar::EDIT.iter().position(|e| e.2 == k).map_or(0, |i| EDIT + i as u32) }

/// ASTRA_SAY=1: tells what happens, to find out where it stops.
fn say(s: &str) { static T: std::sync::OnceLock<Option<Instant>> = std::sync::OnceLock::new(); if let Some(t) = T.get_or_init(|| std::env::var_os("ASTRA_SAY").map(|_| Instant::now())) { eprintln!("{:.2} {s}", t.elapsed().as_secs_f32()); } }
impl ApplicationHandler<Said> for Show {
    fn resumed(&mut self, _: &ActiveEventLoop) { say("the loop runs"); }
    fn user_event(&mut self, el: &ActiveEventLoop, m: Said) {
        if let Said::App(m) = &m { let t = format!("{m:?}"); say(&t.chars().take(60).collect::<String>()); }
        match m {
            Said::End(e) => { self.over = Some(e); el.exit(); }
            #[cfg(target_os = "macos")] Said::Menu(a) if a >= EDIT => { let k = crate::near::bar::EDIT[(a - EDIT) as usize].2; let mut q = ui::Key { cmd: true, ..Default::default() }; for p in k.split('+') { match p { "cmd" => {} "shift" => q.shift = true, p => q.name = p.into() } } if let Some(n) = self.s.front().map(|f| f.n) { self.s.key(n, &q); } }
            m => self.s.said(m),
        } self.wants(el); self.wake();
    }
    fn window_event(&mut self, el: &ActiveEventLoop, id: WindowId, e: WindowEvent) {
        let Some(n) = self.ids.get(&id).copied() else { return }; let Some(i) = self.panes.iter().position(|p| p.n == n) else { return }; let k = self.panes[i].w.scale_factor() as f32; self.wake();
        match e {
            WindowEvent::CloseRequested => self.s.closing(n), WindowEvent::Focused(on) => { self.s.active(n, on); #[cfg(target_os = "macos")] crate::near::lights(&self.panes[i].w); if on && !self.seen { self.seen = true; let d = self.panes[i].w.theme() != Some(winit::window::Theme::Light); self.s.dark(d); } }
            WindowEvent::ThemeChanged(t) => { self.s.dark(t == winit::window::Theme::Dark); #[cfg(target_os = "macos")] crate::near::lights(&self.panes[i].w); }
            WindowEvent::Resized(p) => { let full = self.panes[i].w.fullscreen().is_some(); if p.width > 0 && p.height > 0 { if let Some(f) = self.s.at(n) { f.full = full; } self.s.size(n, p.width as f32 / k, p.height as f32 / k, k); self.panes[i].size = (0, 0); #[cfg(target_os = "macos")] crate::near::lights(&self.panes[i].w); self.beat(el); } }
            WindowEvent::ScaleFactorChanged { .. } => { let p = self.panes[i].w.inner_size(); let k = self.panes[i].w.scale_factor() as f32; self.s.size(n, p.width as f32 / k, p.height as f32 / k, k); }
            WindowEvent::RedrawRequested => { if self.panes[i].shown { self.panes[i].whole = self.panes[i].whole.max(1); self.present(i, None); } self.beat(el); }
            WindowEvent::CursorMoved { position: p, .. } => { if let Some(f) = self.s.at(n) { f.moved(p.x as f32 / k, p.y as f32 / k); } self.point(i); } WindowEvent::CursorLeft { .. } => if let Some(f) = self.s.at(n) { f.leave(); },
            WindowEvent::MouseInput { state, button, .. } => { let b = match button { MouseButton::Left => 0, MouseButton::Right => 1, MouseButton::Middle => 2, MouseButton::Back => 3, _ => 4 }; let sh = self.mods.shift_key(); if let Some(f) = self.s.at(n) { if state.is_pressed() { f.down(b, sh); } else { f.up(); } } }
            // (a click of a wheel moves as far as it does on astraOS)
            WindowEvent::MouseWheel { delta, phase, .. } => if let Some(f) = self.s.at(n) { match delta { MouseScrollDelta::LineDelta(x, y) => f.wheel(-x * 56.0, -y * 56.0, true), MouseScrollDelta::PixelDelta(p) => { f.wheel(-p.x as f32 / k, -p.y as f32 / k, false); if phase == TouchPhase::Ended { f.ui.wheel_end(); } } } },
            WindowEvent::ModifiersChanged(m) => { self.mods = m.state(); let m = self.mods; self.s.mods = cmd(m) as u8 | (m.shift_key() as u8) << 1 | (m.alt_key() as u8) << 2; }
            WindowEvent::KeyboardInput { event, is_synthetic: false, .. } if event.state.is_pressed() => { let q = key(&event, self.mods); if q.name == "alt" && event.repeat { return; } if !q.name.is_empty() { self.s.key(n, &q); } }
            WindowEvent::Ime(Ime::Commit(t)) => self.s.typed(n, &t), WindowEvent::HoveredFile(_) => {}
            WindowEvent::DroppedFile(p) => { use lyra::kit::Says; let p = p.says(); if let Some(f) = self.s.at(n) { let [x, y] = f.ui.mouse.unwrap_or([f.w / 2.0, f.h / 2.0]); if !f.ui.drop_at(x, y, &p) { self.s.send(wire::ToApp::Files(vec![p])); } } }
            _ => {}
        } self.wants(el);
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) { self.beat(el); }
    fn exiting(&mut self, _: &ActiveEventLoop) { self.clip.borrow_mut().take(); }
}
/// The key that gives commands: the one with ⌘ on macOS, Ctrl elsewhere.
fn cmd(m: ModifiersState) -> bool { if cfg!(target_os = "macos") { m.super_key() } else { m.control_key() } }
fn key(e: &KeyEvent, m: ModifiersState) -> ui::Key {
    #[cfg(any(target_os = "macos", windows, target_os = "linux"))] use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    let mut k = ui::Key { cmd: cmd(m), ctrl: m.control_key(), alt: m.alt_key(), shift: m.shift_key(), repeat: e.repeat, ..Default::default() };
    if let Key::Named(n) = &e.logical_key { use NamedKey::*; k.name = match n { Enter => "enter", Escape => "escape", Backspace => "backspace", Tab => "tab", Space => "space", ArrowLeft => "left", ArrowRight => "right", ArrowUp => "up", ArrowDown => "down", Home => "home", End => "end", PageUp => "pageup", PageDown => "pagedown", Delete => "delete", Insert => "insert", Alt => "alt", F1 => "f1", F2 => "f2", F3 => "f3", F4 => "f4", F5 => "f5", F6 => "f6", F7 => "f7", F8 => "f8", F9 => "f9", F10 => "f10", F11 => "f11", F12 => "f12", _ => "" }.into(); if *n == Space && !k.cmd { k.text = " ".into(); } if *n == Alt && cfg!(target_os = "macos") { k.name.clear(); } return k; }
    let base = match e.key_without_modifiers() { Key::Character(c) => c.to_lowercase(), _ => String::new() }; let now = match &e.logical_key { Key::Character(c) => c.to_string(), _ => String::new() }; k.name = if base.is_empty() { now.to_lowercase() } else { base.clone() };
    // (a sign that is written with ⇧ or ⌥, like "=" or "@", is that sign and no command)
    let sign = !now.is_empty() && !now.chars().all(char::is_alphanumeric); if sign && now.to_lowercase() != base { k.name = now.clone(); if k.cmd { k.shift = false; } }
    if let Some(t) = e.text.as_ref().filter(|t| !t.chars().any(char::is_control)) { if !k.cmd && (!k.ctrl || k.alt) { k.text = t.to_string(); if k.text != base { k.alt = false; k.ctrl = false; } } } if k.name.is_empty() { k.name = k.text.clone(); } k
}
impl Show {
    fn wake(&mut self) { self.next = self.next.min(Instant::now()); }
    /// What the stage wants of the windows.
    fn wants(&mut self, el: &ActiveEventLoop) {
        let l: Vec<u32> = self.s.frames.iter().filter(|f| f.asked).map(|f| f.n).collect(); for n in l { if let Some(f) = self.s.at(n) { f.asked = false; } self.s.list(n); }
        for w in std::mem::take(&mut self.s.want) {
            let find = |s: &Show, n: u32| s.panes.iter().position(|p| p.n == n);
            match w {
                Want::Open(n) => { say("open"); if let Err(e) = self.open(el, n) { eprintln!("no window: {e}"); el.exit(); } say("opened"); }
                Want::Show(n) => { say("show"); self.s.tick(0.0); if let Some(i) = find(self, n) { self.draw(i); say("painted"); let p = &mut self.panes[i]; p.w.set_visible(true); p.w.focus_window(); p.shown = true; p.whole = 3; p.w.request_redraw(); say("visible"); #[cfg(target_os = "macos")] crate::near::lights(&p.w); } }
                Want::Title(n) => { let t = self.s.at(n).map(|f| f.spec.title.clone()); if let (Some(i), Some(t)) = (find(self, n), t) { self.panes[i].w.set_title(&t); } }
                Want::Size(n, w, h) => if let Some(i) = find(self, n) { let fixed = self.s.at(n).is_some_and(|f| f.spec.fixed); let p = &self.panes[i].w; let z = LogicalSize::new(w, h); if fixed { p.set_min_inner_size(Some(z)); p.set_max_inner_size(Some(z)); } if let Some(z) = p.request_inner_size(z) { let k = p.scale_factor() as f32; self.s.size(n, z.width as f32 / k, z.height as f32 / k, k); } },
                Want::Close(n) => { if self.s.at(n).is_some() { self.s.closing(n); } else if let Some(i) = find(self, n) { let p = self.panes.remove(i); self.ids.remove(&p.w.id()); } }
                Want::Raise(n) => if let Some(i) = find(self, n) { let p = &self.panes[i].w; p.set_minimized(false); p.focus_window(); }, Want::Min(n) => if let Some(i) = find(self, n) { self.panes[i].w.set_minimized(true); },
                Want::Above(n, on) => if let Some(i) = find(self, n) { self.panes[i].w.set_window_level(if on { winit::window::WindowLevel::AlwaysOnTop } else { winit::window::WindowLevel::Normal }); },
                Want::Full(n) => if let Some(i) = find(self, n) { let p = &self.panes[i].w; p.set_fullscreen(if p.fullscreen().is_some() { None } else { Some(Fullscreen::Borderless(None)) }); }, Want::Zoom(n) => if let Some(i) = find(self, n) { let fixed = self.s.at(n).is_some_and(|f| f.spec.fixed); let p = &self.panes[i].w; if !fixed { p.set_maximized(!p.is_maximized()); } },
                Want::Move(n) => if let Some(i) = find(self, n) { let _ = self.panes[i].w.drag_window(); if let Some(f) = self.s.at(n) { f.free(); } },
                Want::Edge(n, e) => if let Some(i) = find(self, n) { use ResizeDirection::*; let d = match e { 1 => West, 2 => East, 4 => North, 8 => South, 5 => NorthWest, 6 => NorthEast, 9 => SouthWest, _ => SouthEast }; let _ = self.panes[i].w.drag_resize_window(d); if let Some(f) = self.s.at(n) { f.free(); } },
                Want::Copy(s) => { let mut c = self.clip.borrow_mut(); if c.is_none() { *c = arboard::Clipboard::new().ok(); } if let Some(c) = c.as_mut() { let _ = c.set_text(s); } } Want::Paste(n) => self.s.paste(n), Want::Bar => self.menus(),
            }
        }
    }
    #[cfg(target_os = "macos")]
    fn menus(&mut self) { match crate::near::bar::make(&self.s.name, &self.s.menus) { Ok(m) => { m.init_for_nsapp(); self.bar = Some(m); } Err(e) => eprintln!("{e}") } }
    #[cfg(not(target_os = "macos"))]
    fn menus(&mut self) {}
    fn open(&mut self, el: &ActiveEventLoop, n: u32) -> Result<(), String> {
        let Some(f) = self.s.at(n) else { return Ok(()) }; let p = f.spec.clone(); let mut a = Window::default_attributes().with_title(&p.title).with_inner_size(LogicalSize::new(p.w, p.h)).with_min_inner_size(LogicalSize::new(p.min_w.max(160.0), p.min_h.max(120.0))).with_resizable(!p.fixed).with_visible(false);
        #[cfg(target_os = "macos")] { use winit::platform::macos::WindowAttributesExtMacOS; a = a.with_titlebar_transparent(true).with_title_hidden(true).with_fullsize_content_view(true); }
        #[cfg(windows)] { use winit::platform::windows::{CornerPreference, WindowAttributesExtWindows}; a = a.with_decorations(false).with_undecorated_shadow(true).with_corner_preference(CornerPreference::Round).with_window_icon(self::icon()); }
        #[cfg(target_os = "linux")] { use winit::platform::{wayland::WindowAttributesExtWayland as _, x11::WindowAttributesExtX11 as _}; a = winit::platform::wayland::WindowAttributesExtWayland::with_name(a.with_decorations(false), crate::called().0, crate::called().1).with_window_icon(self::icon()); let _ = |a: winit::window::WindowAttributes| a.with_override_redirect(false); }
        if p.fixed { a = a.with_max_inner_size(LogicalSize::new(p.w, p.h)); }
        // (in the middle of the screen, a little above it, and each a bit aside from the last)
        if let Some(m) = el.primary_monitor().or_else(|| el.available_monitors().next()) { let (z, k, o) = (m.size(), m.scale_factor(), m.position()); let (mw, mh) = (z.width as f64 / k, z.height as f64 / k); let d = self.panes.len() as f64 * 26.0; if mw > 300.0 { a = a.with_position(LogicalPosition::new(o.x as f64 / k + ((mw - p.w as f64) / 2.0 + d).max(8.0), o.y as f64 / k + ((mh - p.h as f64) * 0.4 + d).max(30.0))).with_inner_size(LogicalSize::new((p.w as f64).min(mw - 20.0), (p.h as f64).min(mh - 80.0))); } }
        let w = Arc::new(el.create_window(a).map_err(|e| e.to_string())?); w.set_ime_allowed(false); let s = Surface::new(&self.cx, w.clone()).map_err(|e| e.to_string())?; if self.panes.is_empty() { let d = w.theme() != Some(winit::window::Theme::Light); self.s.dark(d); }
        let z = w.inner_size(); let k = w.scale_factor() as f32; self.s.size(n, z.width as f32 / k, z.height as f32 / k, k); self.ids.insert(w.id(), n); self.panes.push(Pane { n, w, s, old: vec![], size: (0, 0), cursor: ui::Cursor::Arrow, shown: false, writes: false, whole: 3 }); Ok(())
    }
    /// The pointer, and whether letters are put together by the system.
    fn point(&mut self, i: usize) {
        let n = self.panes[i].n; let Some(f) = self.s.at(n) else { return }; let [x, y] = f.ui.mouse.unwrap_or([-1.0; 2]); let _ = (x, y); let m = f.at(); let e = f.edge(m[0], m[1]); let c = f.cursor(); let p = &mut self.panes[i];
        if e != 0 { p.cursor = ui::Cursor::Cross; p.w.set_cursor(match e { 1 | 2 => CursorIcon::EwResize, 4 | 8 => CursorIcon::NsResize, 5 | 10 => CursorIcon::NwseResize, _ => CursorIcon::NeswResize }); return; }
        if c != p.cursor { p.cursor = c; use ui::Cursor::*; p.w.set_cursor(match c { Arrow => CursorIcon::Default, Hand => CursorIcon::Pointer, Text => CursorIcon::Text, Grab => CursorIcon::Grab, Grabbing => CursorIcon::Grabbing, Wait => CursorIcon::Progress, Cross => CursorIcon::Crosshair, EastWest => CursorIcon::EwResize, NorthSouth => CursorIcon::NsResize }); }
    }
    /// Time goes on: what moves is painted, and then it is waited for the next picture.
    fn beat(&mut self, el: &ActiveEventLoop) {
        let now = Instant::now(); if now < self.next { el.set_control_flow(ControlFlow::WaitUntil(self.next)); return; }
        let mut dt = (now - self.last).as_secs_f32(); self.last = now; if self.still && dt > 0.02 { ui::pass(dt - 0.016); dt = 0.016; } let _ = ui::soon(); let mut go = self.s.tick(dt.min(0.05)); self.wants(el);
        for i in 0..self.panes.len() { let n = self.panes[i].n; if self.panes[i].shown && self.s.at(n).is_some_and(|f| f.ready && f.dirty) { go = true; self.draw(i); } else if self.panes[i].shown && self.panes[i].whole > 0 { go = true; self.present(i, None); } let wr = self.s.at(n).is_some_and(|f| f.ui.writes()); if wr != self.panes[i].writes { self.panes[i].writes = wr; self.panes[i].w.set_ime_allowed(wr); } }
        self.still = !go; let hz = self.panes.first().and_then(|p| p.w.current_monitor()).and_then(|m| m.refresh_rate_millihertz()).unwrap_or(60_000).clamp(30_000, 240_000); let soon = ui::soon(); self.next = if go { now + Duration::from_secs_f64(1000.0 / hz as f64) } else if soon < 3600.0 { now + Duration::from_secs_f32(soon) } else { now + Duration::from_secs(3600) }; el.set_control_flow(ControlFlow::WaitUntil(self.next));
    }
    fn draw(&mut self, i: usize) { let n = self.panes[i].n; let Some(f) = self.s.at(n) else { return }; let r = f.paint(); if !r.is_empty() || self.panes[i].size == (0, 0) { self.present(i, Some(r)); } }
    /// Brings the picture onto the screen: only what has changed, if the surface still has the rest.
    fn present(&mut self, i: usize, new: Option<Region>) {
        let n = self.panes[i].n; let Some(img) = self.s.at(n).map(|f| f.img.clone()) else { return }; let p = &mut self.panes[i]; let PhysicalSize { width: w, height: h } = p.w.inner_size(); if w == 0 || h == 0 || img.w < 9 { return; }
        if p.size != (w, h) { if p.s.resize(NonZeroU32::new(w).unwrap(), NonZeroU32::new(h).unwrap()).is_err() { return; } p.size = (w, h); p.old.clear(); }
        if let Some(r) = new { p.old.insert(0, r); p.old.truncate(4); } let old = p.old.clone(); let Ok(mut b) = p.s.buffer_mut() else { return }; let age = b.age() as usize; let (cw, ch) = ((img.w as u32).min(w), (img.h as u32).min(h)); let src = img.px(); let iw = img.w as usize;
        let mut parts: Vec<(u32, u32, u32, u32)> = vec![]; if age == 0 || age > old.len() || p.whole > 0 { parts.push((0, 0, cw, ch)); } else { for r in old[..age].iter().flat_map(|r| &r.0) { let (x0, y0, x1, y1) = (r.x0.clamp(0, cw as i32) as u32, r.y0.clamp(0, ch as i32) as u32, r.x1.clamp(0, cw as i32) as u32, r.y1.clamp(0, ch as i32) as u32); if x1 > x0 && y1 > y0 { parts.push((x0, y0, x1, y1)); } } }
        for (x0, y0, x1, y1) in &parts { for y in *y0..*y1 { let (a, c) = (y as usize * w as usize, y as usize * iw); let d = &mut b[a + *x0 as usize..a + *x1 as usize]; for (d, s) in d.iter_mut().zip(&src[c + *x0 as usize..c + *x1 as usize]) { *d = s & 0xffffff; } } }
        // (what is not painted yet while the window grows)
        if cw < w || ch < h { for y in 0..h as usize { let from = if y < ch as usize { cw as usize } else { 0 }; let fill = if y < ch as usize { src[y * iw + cw as usize - 1] } else { src[(ch as usize - 1) * iw] } & 0xffffff; b[y * w as usize + from..(y + 1) * w as usize].fill(fill); } }
        p.w.pre_present_notify(); let d: Vec<softbuffer::Rect> = parts.iter().filter_map(|r| Some(softbuffer::Rect { x: r.0, y: r.1, width: NonZeroU32::new(r.2 - r.0)?, height: NonZeroU32::new(r.3 - r.1)? })).collect(); let whole = p.whole > 0; p.whole = p.whole.saturating_sub(1); let _ = if age == 0 || whole || cw < w || ch < h || cfg!(windows) { b.present() } else { b.present_with_damage(&d) };
    }
}
#[cfg(not(target_os = "macos"))]
fn icon() -> Option<winit::window::Icon> { let i = crate::picture()?; let i = i.cover(64, 64); let mut v = Vec::with_capacity(64 * 64 * 4); for p in i.px() { let a = p >> 24; let f = |s: u32| if a == 0 { 0 } else { ((p >> s & 255) * 255 / a).min(255) as u8 }; v.extend([f(16), f(8), f(0), a as u8]); } winit::window::Icon::from_rgba(v, 64, 64).ok() }
