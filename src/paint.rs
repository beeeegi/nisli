use glyphon::cosmic_text::{Ellipsize, EllipsizeHeightLimit};
use glyphon::{
    Attrs, Buffer, Cache, Color, ContentType, CustomGlyph, Family, FontSystem, Metrics, RasterizedCustomGlyph, Resolution,
    Shaping, SwashCache, TextArea, TextAtlas, TextBounds, TextRenderer, Viewport, Weight, Wrap,
};
use raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
use std::collections::HashMap;
use std::num::NonZeroIsize;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::Threading::GetCurrentProcessId;
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId, PostMessageW, WM_APP};

pub const DONE: u32 = WM_APP + 1;
pub const PAINTED: u32 = WM_APP + 5;
pub const BASE: [f32; 3] = [0.078, 0.086, 0.106];
pub const RAISED: [f32; 3] = [0.086, 0.11, 0.142];
static NEAR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(33);
static FAR: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn tempo(near: u64, far: u64) {
    let span = |fps: u64| match fps {
        0 => 0,
        1..=45 => 33,
        _ => 16,
    };
    NEAR.store(span(near.max(1)), std::sync::atomic::Ordering::Relaxed);
    FAR.store(span(far), std::sync::atomic::Ordering::Relaxed);
}
pub const INK: [u8; 4] = [235, 239, 244, 255];
pub const DIM: [u8; 4] = [204, 212, 223, 255];
pub const FAINT: [u8; 4] = [165, 178, 192, 255];

#[derive(Clone, Copy)]
pub struct Theme {
    pub deep: [f32; 3],
    pub fog: [f32; 3],
    pub warm: [f32; 3],
}

pub const THEMES: [(&str, f32, [f32; 2], [f32; 2], [f32; 3]); 7] = [
    ("Dusk", 212.0, [0.28, 0.69], [0.36, 0.1], [0.957, 0.788, 0.557]),
    ("Ember", 18.0, [0.36, 0.6], [0.44, 0.085], [1.0, 0.69, 0.439]),
    ("Moss", 150.0, [0.22, 0.62], [0.36, 0.085], [0.851, 0.949, 0.541]),
    ("Orchid", 285.0, [0.3, 0.68], [0.4, 0.1], [1.0, 0.702, 0.851]),
    ("Crimson", 350.0, [0.46, 0.5], [0.55, 0.07], [1.0, 0.365, 0.451]),
    ("Abyss", 200.0, [0.52, 0.36], [0.6, 0.045], [0.435, 0.89, 1.0]),
    ("Ash", 220.0, [0.03, 0.66], [0.05, 0.085], [1.0, 1.0, 1.0]),
];

static THEME: std::sync::RwLock<(usize, f32)> = std::sync::RwLock::new((0, 0.0));

pub fn theme() -> Theme {
    theme_at(0.0)
}

fn theme_at(tilt: f32) -> Theme {
    let index = THEME.read().map(|t| t.0).unwrap_or(0);
    let (_, hue, fog, deep, warm) = THEMES[index.min(THEMES.len() - 1)];
    let hue = (hue + tilt).rem_euclid(360.0);
    Theme { deep: hsl(hue, deep[0], deep[1]), fog: hsl(hue, fog[0], fog[1]), warm }
}

fn repaint() {
    if let Ok(mut guard) = SHARED.lock() {
        if let Some(s) = guard.as_mut() {
            for pane in s.panes.values_mut() {
                pane.strip_dirty = true;
            }
        }
    }
    WAKE.notify_all();
}

pub fn tilt(degrees: f32) {
    edit(|p| {
        p.tilt = degrees;
        p.strip_dirty = true;
    });
}

pub fn hue() -> f32 {
    let index = THEME.read().map(|t| t.0).unwrap_or(0);
    THEMES[index.min(THEMES.len() - 1)].1
}

pub fn warm() -> [f32; 3] {
    ACCENT.read().ok().and_then(|a| *a).unwrap_or_else(|| theme().warm)
}

static PACE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);
static ACCENT: std::sync::RwLock<Option<[f32; 3]>> = std::sync::RwLock::new(None);

pub fn set_pace(value: f32) {
    PACE.store(value.clamp(0.3, 3.0).to_bits(), std::sync::atomic::Ordering::Relaxed);
}

pub fn pace() -> f32 {
    f32::from_bits(PACE.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn set_accent(color: Option<[f32; 3]>) {
    if let Ok(mut accent) = ACCENT.write() {
        *accent = color;
    }
    repaint();
}

pub fn hex(text: &str) -> Option<[f32; 3]> {
    let digits = text.trim_start_matches('#');
    if digits.len() != 6 {
        return None;
    }
    let n = u32::from_str_radix(digits, 16).ok()?;
    Some([((n >> 16) & 255) as f32 / 255.0, ((n >> 8) & 255) as f32 / 255.0, (n & 255) as f32 / 255.0])
}

static MIST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

pub fn mist() -> f32 {
    f32::from_bits(MIST.load(std::sync::atomic::Ordering::Relaxed))
}

pub fn set_mist(value: f32) {
    MIST.store(value.clamp(0.0, 1.5).to_bits(), std::sync::atomic::Ordering::Relaxed);
    repaint();
}

pub fn hsl(h: f32, s: f32, l: f32) -> [f32; 3] {
    let h = h.rem_euclid(360.0);
    let c = (1.0 - (2.0 * l - 1.0).abs()) * s;
    let x = c * (1.0 - ((h / 60.0) % 2.0 - 1.0).abs());
    let m = l - c / 2.0;
    let (r, g, b) = match (h / 60.0) as u32 % 6 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    [r + m, g + m, b + m]
}

pub fn set_theme(name: &str) -> bool {
    let Some(index) = THEMES.iter().position(|t| t.0.eq_ignore_ascii_case(name)) else {
        return false;
    };
    if let Ok(mut theme) = THEME.write() {
        theme.0 = index;
    }
    repaint();
    true
}

const HINT: &str = "Search or enter address";

#[derive(Clone, Copy, Default)]
pub struct Quad {
    pub rect: [f32; 4],
    pub fill: [f32; 4],
    pub line: [f32; 4],
    pub radius: f32,
    pub border: f32,
    pub soft: f32,
    pub sweep: bool,
    pub slot: u32,
    pub side: u8,
    pub wisp: bool,
}

#[derive(Clone, Default)]
pub struct Label {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub color: [u8; 4],
    pub width: f32,
    pub icon: bool,
    pub bold: bool,
    pub slot: u32,
    pub side: u8,
    pub face: u8,
    pub rest: String,
    pub clip: f32,
    pub shift: f32,
}

#[derive(Clone, Copy, Default)]
pub struct Picture {
    pub key: u64,
    pub rect: [f32; 4],
    pub slot: u32,
    pub side: u8,
    pub tint: [u8; 4],
}

#[derive(Clone, Copy)]
pub struct Slot {
    pub id: u32,
    pub x: f32,
    pub w: f32,
}

pub struct Icon {
    pub w: u32,
    pub h: u32,
    pub rgba: Vec<u8>,
    pub vector: bool,
    pub mask: bool,
}

fn etch(icon: &Icon, w: u32, h: u32) -> Option<Vec<u8>> {
    let (w, h) = (w.max(1), h.max(1));
    let text = std::str::from_utf8(&icon.rgba).ok()?;
    let stroke = (33.6 / w.min(h) as f32).clamp(2.0, 3.0);
    let text = text.replace("stroke-width=\"2\"", &format!("stroke-width=\"{stroke:.2}\""));
    let tree = resvg::usvg::Tree::from_str(&text, &resvg::usvg::Options::default()).ok()?;
    let n = 4u32;
    let mut map = resvg::tiny_skia::Pixmap::new(w * n, h * n)?;
    let size = tree.size();
    let grow = resvg::tiny_skia::Transform::from_scale((w * n) as f32 / size.width(), (h * n) as f32 / size.height());
    resvg::render(&tree, grow, &mut map.as_mut());
    let data = map.data();
    let mut out = vec![0u8; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            let mut sum = 0u32;
            for sy in 0..n {
                let row = ((y * n + sy) * w * n + x * n) as usize * 4;
                for sx in 0..n as usize {
                    sum += data[row + sx * 4 + 3] as u32;
                }
            }
            out[(y * w + x) as usize] = ((sum + n * n / 2) / (n * n)) as u8;
        }
    }
    Some(out)
}

#[derive(Clone, Default)]
pub struct Scene {
    pub quads: Vec<Quad>,
    pub labels: Vec<Label>,
    pub pictures: Vec<Picture>,
    pub slots: Vec<Slot>,
}

pub fn white(a: f32) -> [f32; 4] {
    [1.0, 1.0, 1.0, a]
}

pub fn tone(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0], c[1], c[2], a]
}

pub fn icon(key: u64, w: u32, h: u32, rgba: Vec<u8>) {
    icons(&[key], w, h, rgba);
}

pub fn icons(keys: &[u64], w: u32, h: u32, rgba: Vec<u8>) {
    if w == 0 || h == 0 || rgba.len() < (w * h * 4) as usize {
        return;
    }
    if let Ok(mut guard) = SHARED.lock() {
        if let Some(s) = guard.as_mut() {
            let icon = Arc::new(Icon { w, h, rgba, vector: false, mask: false });
            for key in keys {
                s.icons.insert(*key, icon.clone());
            }
            for pane in s.panes.values_mut() {
                pane.strip_dirty = true;
            }
        }
    }
    WAKE.notify_all();
}

pub fn mask_icon(key: u64, w: u32, h: u32, alpha: &[u8]) {
    if w == 0 || h == 0 || alpha.len() < (w * h) as usize {
        return;
    }
    let rgba: Vec<u8> = alpha.iter().take((w * h) as usize).flat_map(|a| [255, 255, 255, *a]).collect();
    if let Ok(mut guard) = SHARED.lock() {
        if let Some(s) = guard.as_mut() {
            s.icons.insert(key, Arc::new(Icon { w, h, rgba, vector: false, mask: true }));
        }
    }
    WAKE.notify_all();
}

pub fn has_icon(key: u64) -> bool {
    SHARED.lock().ok().and_then(|g| g.as_ref().map(|s| s.icons.contains_key(&key))).unwrap_or(false)
}

fn resample(icon: &Icon, w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    let (fx, fy) = (icon.w as f32 / w as f32, icon.h as f32 / h as f32);
    let taps = |i: u32, f: f32, max: u32| -> Vec<(u32, f32)> {
        if f <= 1.0 {
            let c = ((i as f32 + 0.5) * f - 0.5).clamp(0.0, (max - 1) as f32);
            let a = c.floor() as u32;
            let t = c - a as f32;
            if t < 0.001 || a + 1 >= max { vec![(a, 1.0)] } else { vec![(a, 1.0 - t), (a + 1, t)] }
        } else {
            let (from, to) = (i as f32 * f, ((i + 1) as f32 * f).min(max as f32));
            let mut list = Vec::new();
            let mut s = from.floor() as u32;
            while (s as f32) < to && s < max {
                let cover = to.min(s as f32 + 1.0) - from.max(s as f32);
                if cover > 0.0 {
                    list.push((s, cover));
                }
                s += 1;
            }
            list
        }
    };
    let xs: Vec<Vec<(u32, f32)>> = (0..w).map(|x| taps(x, fx, icon.w)).collect();
    for y in 0..h {
        let ys = taps(y, fy, icon.h);
        for x in 0..w {
            let mut sum = [0f32; 4];
            let mut weight = 0f32;
            for (sy, wy) in &ys {
                for (sx, wx) in &xs[x as usize] {
                    let i = ((sy * icon.w + sx) * 4) as usize;
                    let part = wx * wy;
                    let a = icon.rgba[i + 3] as f32 * part;
                    sum[0] += icon.rgba[i] as f32 * a;
                    sum[1] += icon.rgba[i + 1] as f32 * a;
                    sum[2] += icon.rgba[i + 2] as f32 * a;
                    sum[3] += a;
                    weight += part;
                }
            }
            let o = ((y * w + x) * 4) as usize;
            if sum[3] > 0.0 && weight > 0.0 {
                out[o] = (sum[0] / sum[3]).round().min(255.0) as u8;
                out[o + 1] = (sum[1] / sum[3]).round().min(255.0) as u8;
                out[o + 2] = (sum[2] / sum[3]).round().min(255.0) as u8;
                out[o + 3] = (sum[3] / weight).round().min(255.0) as u8;
            }
        }
    }
    out
}

pub struct Fade {
    pub open: bool,
    since: Instant,
    from: f32,
    rise: f32,
    fall: f32,
}

impl Fade {
    fn new(rise: f32, fall: f32) -> Self {
        Self { open: false, since: Instant::now(), from: 0.0, rise, fall }
    }

    pub fn value(&self) -> f32 {
        let ms = self.since.elapsed().as_secs_f32() * 1000.0 / pace();
        if self.open {
            let t = (ms / self.rise).min(1.0);
            self.from + (1.0 - self.from) * (1.0 - (1.0 - t).powi(4))
        } else {
            let t = (ms / self.fall).min(1.0);
            self.from * (1.0 - t).powi(2)
        }
    }

    pub fn set(&mut self, open: bool) -> bool {
        if self.open == open {
            return false;
        }
        self.from = self.value();
        self.open = open;
        self.since = Instant::now();
        true
    }
}

pub struct Pane {
    strip_window: isize,
    over_window: isize,
    pub strip: Scene,
    pub strip_size: (u32, u32),
    pub strip_dirty: bool,
    pub bands: Vec<[u32; 4]>,
    pub lamp: [f32; 2],
    pub paused: bool,
    pub over_size: (u32, u32),
    pub scale: f32,
    pub bar: Fade,
    pub anchor: [f32; 3],
    pub text: String,
    pub chosen: bool,
    pub caret: usize,
    pub mark: Option<usize>,
    pub stops: Vec<(usize, f32)>,
    pub bar_rows: usize,
    pub bar_scene: Scene,
    pub menu: Fade,
    pub menu_scene: Scene,
    pub menu_dirty: bool,
    pub cards: Vec<[f32; 5]>,
    pub shade: Vec<Quad>,
    pub shore: Fade,
    pub shore_scene: Scene,
    pub shore_dirty: bool,
    pub toast: Fade,
    pub toast_scene: Scene,
    pub toast_rect: [i32; 4],
    pub veil: Fade,
    pub veil_text: String,
    pub veil_icon: String,
    pub rest: Scene,
    pub rest_rect: [i32; 4],
    pub tilt: f32,
    pub stage: [f32; 4],
    pub shore_right: bool,
    pub sheet: bool,
    pub find: bool,
    pub found: (i32, i32),
    pub intro: Option<Instant>,
    pub intro_armed: bool,
    pub intro_clock: f32,
    pub intro_last: Option<Instant>,
    pub skip: f32,
    edited: bool,
}

pub const INTRO: f32 = 3.15;

pub fn slow() -> f32 {
    if cfg!(debug_assertions) { std::env::var("NISLI_INTRO_SLOW").ok().and_then(|v| v.parse().ok()).unwrap_or(1.0) } else { 1.0 }
}

pub fn anchor_of(p: &Pane) -> [f32; 3] {
    if !p.find {
        return p.anchor;
    }
    let k = p.scale;
    let w = (360.0 * k).round();
    let s = p.stage;
    let right = if s[2] > 0.0 { s[0] + s[2] } else { p.over_size.0 as f32 };
    [(right - w - 24.0 * k).round(), (s[1] + 20.0 * k).round(), w]
}

struct Shared {
    panes: HashMap<isize, Pane>,
    icons: HashMap<u64, Arc<Icon>>,
    gone: Vec<isize>,
}

#[derive(Clone, Copy)]
pub struct BarBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub line: f32,
    pub row: f32,
}

pub fn bar_box(anchor: [f32; 3], scale: f32, rows: usize) -> BarBox {
    let row = 44.0 * scale;
    let list = if rows > 0 { rows as f32 * 44.0 * scale + 44.0 * scale } else { 0.0 };
    BarBox {
        x: anchor[0] - 6.0 * scale,
        y: anchor[1] - 6.0 * scale,
        w: anchor[2] + 12.0 * scale,
        h: row + list,
        line: anchor[1] - 6.0 * scale + row / 2.0,
        row,
    }
}

static SHARED: Mutex<Option<Shared>> = Mutex::new(None);
static WAKE: Condvar = Condvar::new();
static FREED: Condvar = Condvar::new();
static LOST: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn edit<R>(f: impl FnOnce(&mut Pane) -> R) -> Option<R> {
    let id = crate::shell::window() as isize;
    let mut guard = SHARED.lock().ok()?;
    let out = guard.as_mut()?.panes.get_mut(&id).map(|p| {
        p.edited = true;
        f(p)
    });
    WAKE.notify_all();
    out
}

fn mark(id: isize) {
    if let Ok(mut guard) = SHARED.lock() {
        if let Some(pane) = guard.as_mut().and_then(|s| s.panes.get_mut(&id)) {
            pane.strip_dirty = true;
        }
    }
}

pub fn prewarm() {
    let Ok(mut guard) = SHARED.lock() else {
        return;
    };
    if guard.is_none() {
        let icons = crate::lucide::ICONS
            .iter()
            .map(|(name, body)| (crate::lucide::key(name), Arc::new(Icon { w: 0, h: 0, rgba: crate::lucide::svg(body).into_bytes(), vector: true, mask: false })))
            .collect();
        *guard = Some(Shared { panes: HashMap::new(), icons, gone: Vec::new() });
        std::thread::spawn(|| {
            run();
            while LOST.swap(false, std::sync::atomic::Ordering::Relaxed) {
                let mut wait = 500;
                std::thread::sleep(Duration::from_millis(wait));
                while !run() {
                    wait = (wait * 2).min(4000);
                    std::thread::sleep(Duration::from_millis(wait));
                }
            }
        });
    }
}

pub fn add(window: HWND, strip: HWND, over: HWND) {
    prewarm();
    let pane = Pane {
        strip_window: strip as isize,
        over_window: over as isize,
        strip: Scene::default(),
        strip_size: (16, 16),
        strip_dirty: false,
        bands: Vec::new(),
        lamp: [60.0, 22.0],
        paused: false,
        over_size: (16, 16),
        scale: 1.0,
        bar: Fade::new(200.0, 130.0),
        anchor: [0.0, 0.0, 400.0],
        text: String::new(),
        chosen: false,
        caret: 0,
        mark: None,
        stops: Vec::new(),
        bar_rows: 0,
        bar_scene: Scene::default(),
        menu: Fade::new(140.0, 100.0),
        menu_scene: Scene::default(),
        menu_dirty: false,
        cards: Vec::new(),
        shade: Vec::new(),
        shore: Fade::new(340.0, 190.0),
        shore_scene: Scene::default(),
        shore_dirty: false,
        toast: Fade::new(300.0, 200.0),
        toast_scene: Scene::default(),
        toast_rect: [0; 4],
        veil: Fade::new(240.0, 520.0),
        veil_text: String::new(),
        veil_icon: String::new(),
        rest: Scene::default(),
        rest_rect: [0; 4],
        tilt: 0.0,
        stage: [0.0; 4],
        shore_right: false,
        sheet: false,
        find: false,
        found: (0, 0),
        intro: None,
        intro_armed: false,
        intro_clock: 0.0,
        intro_last: None,
        skip: 0.0,
        edited: false,
    };
    let Ok(mut guard) = SHARED.lock() else {
        return;
    };
    match guard.as_mut() {
        Some(s) => {
            s.panes.insert(window as isize, pane);
        }
        None => {}
    }
    WAKE.notify_all();
}

pub fn remove(window: HWND) {
    let id = window as isize;
    let Ok(mut guard) = SHARED.lock() else {
        return;
    };
    let Some(s) = guard.as_mut() else {
        return;
    };
    if s.panes.remove(&id).is_none() {
        return;
    }
    s.gone.push(id);
    WAKE.notify_all();
    let until = Instant::now() + Duration::from_millis(500);
    while guard.as_ref().is_some_and(|s| s.gone.contains(&id)) {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match FREED.wait_timeout(guard, left) {
            Ok((next, _)) => guard = next,
            Err(_) => return,
        }
    }
}

struct Target {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    viewport: Viewport,
    text: TextRenderer,
    view: wgpu::Buffer,
    bind: wgpu::BindGroup,
    cut: wgpu::BindGroup,
    epoch: u64,
}

type Key = (String, String, u32, u8, u32);

fn pack(q: &Quad) -> [f32; 16] {
    let mut out = [0.0; 16];
    out[..4].copy_from_slice(&q.rect);
    out[4..8].copy_from_slice(&q.fill);
    out[8..12].copy_from_slice(&q.line);
    out[12] = q.radius;
    out[13] = q.border;
    out[14] = q.soft;
    out[15] = if q.wisp { 2.0 } else { q.sweep as u8 as f32 };
    out
}

struct Gpu {
    device: wgpu::Device,
    queue: wgpu::Queue,
    quads: wgpu::RenderPipeline,
    eraser: wgpu::RenderPipeline,
    fonts: FontSystem,
    swash: SwashCache,
    atlas: TextAtlas,
    shaped: HashMap<Key, Buffer>,
    blank: Buffer,
    ids: HashMap<u64, u16>,
    pics: HashMap<u16, Arc<Icon>>,
    start: Instant,
    epoch: u64,
}

fn surface(instance: &wgpu::Instance, hwnd: isize) -> Option<wgpu::Surface<'static>> {
    let target = wgpu::SurfaceTargetUnsafe::RawHandle {
        raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())),
        raw_window_handle: RawWindowHandle::Win32(Win32WindowHandle::new(NonZeroIsize::new(hwnd)?)),
    };
    unsafe { instance.create_surface_unsafe(target) }.ok()
}

fn key(label: &Label) -> Key {
    let kind = label.icon as u8 | (label.bold as u8) << 1 | label.face << 2;
    (label.text.clone(), label.rest.clone(), (label.size * 100.0) as u32, kind, (label.width.max(1.0) / 3.0) as u32)
}

impl Gpu {
    fn shape(&mut self, label: &Label) {
        let key = key(label);
        if self.shaped.contains_key(&key) {
            return;
        }
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(label.size, label.size * 1.3));
        buffer.set_wrap(Wrap::None);
        if !label.icon {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
        }
        buffer.set_size(Some(if label.icon { label.size * 2.0 } else { label.width.max(1.0) }), Some(label.size * 1.3));
        let (family, weight) = if label.icon {
            ("Segoe Fluent Icons", 400)
        } else {
            match label.face {
                1 => ("Recursive Sans Casual Static", 800),
                2 => ("Recursive Mono Linear Static", 400),
                _ => ("Recursive Sans Linear Static", if label.bold { 600 } else { 400 }),
            }
        };
        let attrs = Attrs::new().family(Family::Name(family)).weight(Weight(weight));
        if label.rest.is_empty() {
            buffer.set_text(&label.text, &attrs, Shaping::Advanced, None);
        } else {
            let soft = Attrs::new().family(Family::Name(family)).weight(Weight(400)).color(Color::rgba(FAINT[0], FAINT[1], FAINT[2], 255));
            buffer.set_rich_text([(label.text.as_str(), attrs.clone()), (label.rest.as_str(), soft)], &attrs, Shaping::Advanced, None);
        }
        buffer.shape_until_scroll(&mut self.fonts, false);
        self.shaped.insert(key, buffer);
    }

    fn stops(&mut self, label: &Label) -> Vec<(usize, f32)> {
        self.shape(label);
        let mut out = vec![(0, 0.0)];
        if let Some(run) = self.shaped.get(&key(label)).and_then(|b| b.layout_runs().next()) {
            for glyph in run.glyphs.iter() {
                out.push((glyph.start, glyph.x));
            }
            let end = run.glyphs.iter().map(|g| g.x + g.w).fold(run.line_w, f32::max);
            out.push((label.text.len(), end));
        }
        out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        out.dedup_by_key(|s| s.0);
        out
    }

    fn learn(&mut self, icons: Vec<(u64, Arc<Icon>)>) {
        for (key, icon) in icons {
            match self.ids.get(&key).and_then(|id| self.pics.get_mut(id)) {
                Some(pic) if Arc::ptr_eq(pic, &icon) || (pic.w == icon.w && pic.h == icon.h && pic.rgba == icon.rgba) => *pic = icon,
                _ => {
                    let Ok(id) = u16::try_from(self.pics.len() + 1) else {
                        continue;
                    };
                    self.ids.insert(key, id);
                    self.pics.insert(id, icon);
                }
            }
        }
    }

    fn target(&mut self, surface: wgpu::Surface<'static>, config: wgpu::SurfaceConfiguration, cache: &Cache) -> Target {
        let view = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.quads.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() }],
        });
        let cut = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.eraser.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() }],
        });
        let text = TextRenderer::new(&mut self.atlas, &self.device, wgpu::MultisampleState::default(), None);
        Target { surface, config, viewport: Viewport::new(&self.device, cache), text, view, bind, cut, epoch: 0 }
    }

    fn draw(
        &mut self,
        target: &mut Target,
        size: (u32, u32),
        clear: wgpu::Color,
        scene: &Scene,
        under: Option<(&wgpu::RenderPipeline, &wgpu::BindGroup, &[[u32; 4]])>,
        shade: &[Quad],
        holes: &[Quad],
        trims: &[Quad],
        reuse: bool,
    ) -> bool {
        let max = self.device.limits().max_texture_dimension_2d;
        let size = (size.0.min(max), size.1.min(max));
        let mut keep = reuse && target.epoch == self.epoch;
        if target.config.width != size.0 || target.config.height != size.1 {
            target.config.width = size.0;
            target.config.height = size.1;
            target.surface.configure(&self.device, &target.config);
            keep = false;
        }
        let time = self.start.elapsed().as_secs_f32();
        self.queue.write_buffer(&target.view, 0, bytemuck::cast_slice(&[size.0 as f32, size.1 as f32, 1.0, time]));
        let upload = |list: &[[f32; 16]]| {
            (!list.is_empty()).then(|| {
                let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
                    label: None,
                    size: std::mem::size_of_val(list) as u64,
                    usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                self.queue.write_buffer(&buffer, 0, bytemuck::cast_slice(list));
                buffer
            })
        };
        let instances: Vec<[f32; 16]> = scene.quads.iter().map(pack).collect();
        let dims: Vec<[f32; 16]> = shade.iter().map(pack).collect();
        let dim_buffer = upload(&dims);
        let cuts: Vec<[f32; 16]> = holes.iter().map(pack).collect();
        let cut_buffer = upload(&cuts);
        let ends: Vec<[f32; 16]> = trims.iter().map(pack).collect();
        let end_buffer = upload(&ends);
        let buffer = upload(&instances);

        target.viewport.update(&self.queue, Resolution { width: size.0, height: size.1 });
        if LOST.load(std::sync::atomic::Ordering::Relaxed) {
            return false;
        }
        let prepared = if keep {
            true
        } else {
        if self.shaped.len() > 700 {
            self.shaped.clear();
        }
        for label in &scene.labels {
            self.shape(label);
        }
        let glyphs: Vec<CustomGlyph> = scene
            .pictures
            .iter()
            .filter_map(|p| {
                Some(CustomGlyph {
                    id: *self.ids.get(&p.key)?,
                    left: p.rect[0],
                    top: p.rect[1],
                    width: p.rect[2],
                    height: p.rect[3],
                    color: (p.tint[3] > 0).then(|| Color::rgba(p.tint[0], p.tint[1], p.tint[2], p.tint[3])),
                    snap_to_physical_pixel: true,
                    metadata: 0,
                })
            })
            .collect();
        let mut areas: Vec<TextArea> = scene
            .labels
            .iter()
            .filter_map(|label| {
                let buffer = self.shaped.get(&key(label))?;
                let [r, g, b, a] = label.color;
                let wide = || buffer.layout_runs().next().map(|run| run.line_w).unwrap_or(0.0);
                let left = match label.side {
                    3 => (label.x - wide() / 2.0).round(),
                    4 => (label.x - wide()).round(),
                    _ => label.x,
                };
                Some(TextArea {
                    buffer,
                    left: left - label.shift,
                    top: label.y - label.size * 0.65,
                    scale: 1.0,
                    bounds: TextBounds {
                        left: left as i32 - 1,
                        top: (label.y - label.size) as i32,
                        right: (left + if label.clip > 0.0 { label.clip } else if label.icon { label.size * 2.0 } else { label.width }) as i32 + 1,
                        bottom: (label.y + label.size) as i32,
                    },
                    default_color: Color::rgba(r, g, b, a),
                    custom_glyphs: &[],
                })
            })
            .collect();
        if !glyphs.is_empty() {
            areas.push(TextArea {
                buffer: &self.blank,
                left: 0.0,
                top: 0.0,
                scale: 1.0,
                bounds: TextBounds { left: 0, top: 0, right: size.0 as i32, bottom: size.1 as i32 },
                default_color: Color::rgba(255, 255, 255, 255),
                custom_glyphs: &glyphs,
            });
        }
        let pics = &self.pics;
        let done = target
            .text
            .prepare_with_custom(
                &self.device,
                &self.queue,
                &mut self.fonts,
                &mut self.atlas,
                &target.viewport,
                areas,
                &mut self.swash,
                |request| {
                    let icon = pics.get(&request.id)?;
                    if icon.vector {
                        return Some(RasterizedCustomGlyph { data: etch(icon, request.width as u32, request.height as u32)?, content_type: ContentType::Mask });
                    }
                    if icon.mask {
                        let full = resample(icon, request.width as u32, request.height as u32);
                        return Some(RasterizedCustomGlyph { data: full.chunks(4).map(|p| p[3]).collect(), content_type: ContentType::Mask });
                    }
                    Some(RasterizedCustomGlyph {
                        data: resample(icon, request.width as u32, request.height as u32),
                        content_type: ContentType::Color,
                    })
                },
            )
            .is_ok();
        if done {
            target.epoch = self.epoch;
        }
        done
        };

        let frame = match target.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                std::thread::sleep(Duration::from_millis(8));
                return false;
            }
            _ => {
                target.surface.configure(&self.device, &target.config);
                return false;
            }
        };
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if let Some((pipeline, bind, bands)) = under {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, bind, &[]);
                for band in bands {
                    let x = band[0].min(size.0);
                    let y = band[1].min(size.1);
                    let w = band[2].min(size.0 - x);
                    let h = band[3].min(size.1 - y);
                    if w > 0 && h > 0 {
                        pass.set_scissor_rect(x, y, w, h);
                        pass.draw(0..3, 0..1);
                    }
                }
                if let Some(buffer) = &dim_buffer {
                    pass.set_pipeline(&self.quads);
                    pass.set_bind_group(0, &target.bind, &[]);
                    pass.set_vertex_buffer(0, buffer.slice(..));
                    for band in bands {
                        let x = band[0].min(size.0);
                        let y = band[1].min(size.1);
                        let w = band[2].min(size.0 - x);
                        let h = band[3].min(size.1 - y);
                        if w > 0 && h > 0 {
                            pass.set_scissor_rect(x, y, w, h);
                            pass.draw(0..4, 0..dims.len() as u32);
                        }
                    }
                }
                pass.set_scissor_rect(0, 0, size.0, size.1);
            }
            if let Some(buffer) = &cut_buffer {
                pass.set_pipeline(&self.eraser);
                pass.set_bind_group(0, &target.cut, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, 0..cuts.len() as u32);
            }
            if let Some(buffer) = &buffer {
                pass.set_pipeline(&self.quads);
                pass.set_bind_group(0, &target.bind, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, 0..instances.len() as u32);
            }
            if prepared {
                let _ = target.text.render(&self.atlas, &target.viewport, &mut pass);
            }
            if let Some(buffer) = &end_buffer {
                pass.set_pipeline(&self.eraser);
                pass.set_bind_group(0, &target.cut, &[]);
                pass.set_vertex_buffer(0, buffer.slice(..));
                pass.draw(0..4, 0..ends.len() as u32);
            }
        }
        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        true
    }
}

struct Back {
    icons: Vec<(u64, Arc<Icon>)>,
    scene: Scene,
    size: (u32, u32),
    bands: Vec<[u32; 4]>,
    lamp: [f32; 2],
    scale: f32,
    tilt: f32,
    thick: f32,
    same: bool,
}

struct Over {
    same: bool,
    bar: f32,
    menu: f32,
    text: String,
    chosen: bool,
    caret: usize,
    mark: Option<usize>,
    rows: usize,
    list: Scene,
    icons: Vec<(u64, Arc<Icon>)>,
    scene: Scene,
    size: (u32, u32),
    scale: f32,
    anchor: [f32; 3],
    shore: f32,
    shore_scene: Scene,
    cards: Vec<[f32; 5]>,
    shade: Vec<Quad>,
    live: bool,
    toast: f32,
    toast_scene: Scene,
    veil: f32,
    rising: bool,
    veil_text: String,
    veil_icon: String,
    rest: Scene,
    stage: [f32; 4],
    shore_right: bool,
    sheet: bool,
    find: bool,
    found: (i32, i32),
    intro: f32,
}

struct Haze {
    view: wgpu::TextureView,
    bind: wgpu::BindGroup,
    bind_over: wgpu::BindGroup,
    size: (u32, u32),
}

fn haze(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
    size: (u32, u32),
    blit: &wgpu::RenderPipeline,
    uniform: &wgpu::Buffer,
    uniform_over: &wgpu::Buffer,
    sampler: &wgpu::Sampler,
) -> Haze {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    let group = |buffer: &wgpu::Buffer| {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &blit.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: buffer.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&view) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(sampler) },
            ],
        })
    };
    let (bind, bind_over) = (group(uniform), group(uniform_over));
    Haze { view, bind, bind_over, size }
}

struct Job {
    id: isize,
    strip: Option<Back>,
    over: Option<Over>,
}

struct Stage {
    strip: Target,
    over: Target,
    shown: bool,
    drawn_menu: f32,
    last: Instant,
    tick: Instant,
    live: HashMap<u32, [f32; 2]>,
    moving: bool,
    resized: Instant,
    born: Instant,
    sized_first: Option<Instant>,
    told_intro: bool,
    strip_hwnd: isize,
    last_over: Instant,
    sized: (u32, u32),
    tall: Option<f32>,
    lamp: [f32; 2],
    fog: Option<Haze>,
    drawn_shore: f32,
    drawn_extra: f32,
    masked: bool,
    wide: bool,
    air: [f32; 20],
    scroll: f32,
    told: (String, f32),
}

fn front() -> bool {
    unsafe {
        let mut owner = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut owner);
        owner == GetCurrentProcessId()
    }
}

fn breathe(gpu: &Gpu, view: &wgpu::TextureView, mist: &wgpu::RenderPipeline, bind: &wgpu::BindGroup, size: (u32, u32), bands: Option<&[[u32; 4]]>) {
    let clear = wgpu::Color { r: BASE[0] as f64, g: BASE[1] as f64, b: BASE[2] as f64, a: 1.0 };
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(clear), store: wgpu::StoreOp::Store },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(mist);
        pass.set_bind_group(0, bind, &[]);
        match bands {
            None => pass.draw(0..3, 0..1),
            Some(bands) => {
                for band in bands {
                    let x = (band[0] / 2).saturating_sub(2).min(size.0);
                    let y = (band[1] / 2).saturating_sub(2).min(size.1);
                    let w = (band[2] / 2 + 5).min(size.0 - x);
                    let h = (band[3] / 2 + 5).min(size.1 - y);
                    if w > 0 && h > 0 {
                        pass.set_scissor_rect(x, y, w, h);
                        pass.draw(0..3, 0..1);
                    }
                }
            }
        }
    }
    gpu.queue.submit(Some(encoder.finish()));
}

fn used(scene: &Scene, icons: &HashMap<u64, Arc<Icon>>) -> Vec<(u64, Arc<Icon>)> {
    scene.pictures.iter().filter_map(|p| Some((p.key, icons.get(&p.key)?.clone()))).collect()
}

fn settle(scene: &Scene, live: &mut HashMap<u32, [f32; 2]>, dt: f32, snap: bool) -> (Scene, bool) {
    let pull = 1.0 - (-dt * 17.0).exp();
    let mut moving = false;
    let mut now: HashMap<u32, ([f32; 2], Slot)> = HashMap::new();
    let fresh = live.is_empty() || snap;
    for slot in &scene.slots {
        let at = match live.get(&slot.id) {
            Some(at) if !fresh => {
                let next = [at[0] + (slot.x - at[0]) * pull, at[1] + (slot.w - at[1]) * pull];
                if (next[0] - slot.x).abs() + (next[1] - slot.w).abs() > 0.35 {
                    moving = true;
                    next
                } else {
                    [slot.x, slot.w]
                }
            }
            None if !fresh => {
                moving = true;
                [slot.x, 0.0]
            }
            _ => [slot.x, slot.w],
        };
        now.insert(slot.id, (at, *slot));
    }
    live.clear();
    live.extend(now.iter().map(|(id, (at, _))| (*id, *at)));
    if !moving {
        return (scene.clone(), false);
    }

    let shift = |slot: u32, side: u8| -> Option<(f32, f32, f32)> {
        if slot == 0 {
            return Some((0.0, 0.0, 1.0));
        }
        let (at, goal) = now.get(&slot)?;
        let (dx, dw) = (at[0] - goal.x, at[1] - goal.w);
        let seen = (at[1] / goal.w.max(1.0)).clamp(0.0, 1.0);
        Some(match side {
            1 => (dx + dw, 0.0, seen),
            2 => (dx, dw, seen),
            _ => (dx, 0.0, seen),
        })
    };
    let mut out = Scene::default();
    for quad in &scene.quads {
        let Some((dx, dw, seen)) = shift(quad.slot, quad.side) else {
            continue;
        };
        let mut quad = *quad;
        quad.rect[0] += dx;
        quad.rect[2] += dw;
        if quad.rect[2] < 1.0 {
            continue;
        }
        quad.fill[3] *= seen;
        quad.line[3] *= seen;
        out.quads.push(quad);
    }
    for label in &scene.labels {
        let Some((dx, dw, seen)) = shift(label.slot, label.side) else {
            continue;
        };
        let mut label = label.clone();
        label.x += dx;
        label.width += dw;
        if label.width < 8.0 || seen < 0.5 {
            continue;
        }
        label.color[3] = (label.color[3] as f32 * seen * seen) as u8;
        out.labels.push(label);
    }
    for picture in &scene.pictures {
        let Some((dx, _, seen)) = shift(picture.slot, picture.side) else {
            continue;
        };
        if seen < 0.75 {
            continue;
        }
        let mut picture = *picture;
        picture.rect[0] = (picture.rect[0] + dx).round();
        out.pictures.push(picture);
    }
    (out, true)
}

fn run() -> bool {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = wgpu::Backends::DX12;
    desc.flags = wgpu::InstanceFlags::empty();
    desc.backend_options.dx12.presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
    let instance = wgpu::Instance::new(desc);
    let probe = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_EX_NOREDIRECTIONBITMAP, WS_POPUP};
        CreateWindowExW(WS_EX_NOREDIRECTIONBITMAP, windows_sys::w!("STATIC"), windows_sys::w!(""), WS_POPUP, 0, 0, 8, 8, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null())
    };
    let Some(over_surface) = surface(&instance, probe as isize) else {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(probe) };
        return false;
    };
    let Ok(adapter) = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter: false,
        compatible_surface: Some(&over_surface),
        apply_limit_buckets: false,
    })) else {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(probe) };
        return false;
    };
    let Ok((device, queue)) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::default().using_resolution(adapter.limits()),
        memory_hints: wgpu::MemoryHints::MemoryUsage,
        ..Default::default()
    })) else {
        unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(probe) };
        return false;
    };
    device.on_uncaptured_error(Arc::new(|e: wgpu::Error| eprintln!("wgpu: {e}")));
    device.set_device_lost_callback(|_, _| LOST.store(true, std::sync::atomic::Ordering::Relaxed));

    let caps = over_surface.get_capabilities(&adapter);
    let format = caps.formats.iter().copied().find(|f| !f.is_srgb()).unwrap_or(caps.formats[0]);
    let alpha_mode = if caps.alpha_modes.contains(&wgpu::CompositeAlphaMode::PreMultiplied) {
        wgpu::CompositeAlphaMode::PreMultiplied
    } else {
        caps.alpha_modes[0]
    };
    let config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format,
        width: 0,
        height: 0,
        present_mode: wgpu::PresentMode::Fifo,
        alpha_mode,
        view_formats: vec![],
        desired_maximum_frame_latency: 1,
        color_space: wgpu::SurfaceColorSpace::Auto,
    };

    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(include_str!("quad.wgsl").into()),
    });
    let quads = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
            })],
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });

    let eraser = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[Some(wgpu::VertexBufferLayout {
                array_stride: 64,
                step_mode: wgpu::VertexStepMode::Instance,
                attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4],
            })],
        },
        primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState {
                    color: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                    alpha: wgpu::BlendComponent {
                        src_factor: wgpu::BlendFactor::Zero,
                        dst_factor: wgpu::BlendFactor::OneMinusSrcAlpha,
                        operation: wgpu::BlendOperation::Add,
                    },
                }),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });

    let mist_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(include_str!("mist.wgsl").into()),
    });
    let mist = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &mist_shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &mist_shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let blit_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(include_str!("blit.wgsl").into()),
    });
    let blit = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &blit_shader,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: &blit_shader,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::REPLACE),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    });
    let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        ..Default::default()
    });
    let air = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: 80,
        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let air_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &mist.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: air.as_entire_binding() }],
    });

    let cache = Cache::new(&device);
    let atlas = TextAtlas::new(&device, &queue, &cache, format);
    let mut fonts = FontSystem::new();
    for face in [
        include_bytes!("../assets/fonts/RecursiveSansLnrSt-Regular.ttf").as_slice(),
        include_bytes!("../assets/fonts/RecursiveSansLnrSt-SemiBold.ttf").as_slice(),
        include_bytes!("../assets/fonts/RecursiveSansCslSt-ExtraBd.ttf").as_slice(),
        include_bytes!("../assets/fonts/RecursiveMonoLnrSt-Regular.ttf").as_slice(),
    ] {
        fonts.db_mut().load_font_data(face.to_vec());
    }
    let blank = Buffer::new(&mut fonts, Metrics::new(10.0, 12.0));
    let mut gpu = Gpu {
        device,
        queue,
        quads,
        eraser,
        fonts,
        swash: SwashCache::new(),
        atlas,
        shaped: HashMap::new(),
        blank,
        ids: HashMap::new(),
        pics: HashMap::new(),
        start: Instant::now(),
        epoch: 1,
    };
    let stage = |gpu: &mut Gpu, strip: wgpu::Surface<'static>, over: wgpu::Surface<'static>| Stage {
        strip: gpu.target(strip, config.clone(), &cache),
        over: gpu.target(over, config.clone(), &cache),
        shown: false,
        drawn_menu: -1.0,
        last: Instant::now(),
        tick: Instant::now(),
        live: HashMap::new(),
        moving: false,
        resized: Instant::now(),
        born: Instant::now(),
        sized_first: None,
        told_intro: false,
        strip_hwnd: 0,
        last_over: Instant::now(),
        sized: (0, 0),
        tall: None,
        lamp: [60.0, 22.0],
        fog: None,
        drawn_shore: -1.0,
        drawn_extra: -1.0,
        masked: false,
        wide: false,
        air: [0.0; 20],
        scroll: 0.0,
        told: (String::new(), -1.0),
    };
    let mut stages: HashMap<isize, Stage> = HashMap::new();
    let mut failed: Vec<isize> = Vec::new();
    let mut clock = 0.0f32;
    let mut seen = Instant::now();
    drop(over_surface);
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(probe) };

    loop {
        if LOST.load(std::sync::atomic::Ordering::Relaxed) {
            return true;
        }
        let (jobs, fresh, gone, still) = {
            let mut guard = SHARED.lock().unwrap();
            loop {
                let s = guard.as_mut().unwrap();
                let gone = s.gone.clone();
                let fresh: Vec<(isize, isize, isize)> = s
                    .panes
                    .iter()
                    .filter(|(id, _)| !stages.contains_key(*id) && !failed.contains(*id))
                    .map(|(id, p)| (*id, p.strip_window, p.over_window))
                    .collect();
                let mut jobs = Vec::new();
                let mut nap = Duration::from_millis(400);
                let span = if front() { NEAR.load(std::sync::atomic::Ordering::Relaxed) } else { FAR.load(std::sync::atomic::Ordering::Relaxed) };
                let still = span == 0;
                let beat = Duration::from_millis(span.max(16) as u64);
                let icons = &s.icons;
                for (id, p) in s.panes.iter_mut() {
                    let Some(st) = stages.get_mut(id) else {
                        continue;
                    };
                    let (bar, menu, shore) = (p.bar.value(), p.menu.value(), p.shore.value());
                    let (toast, veil) = (p.toast.value(), p.veil.value());
                    if p.intro_armed && p.intro.is_some() {
                        let now = Instant::now();
                        let dt = p.intro_last.map(|l| (now - l).as_secs_f32()).unwrap_or(0.0).min(1.0 / 30.0);
                        p.intro_clock += dt / slow();
                        p.intro_last = Some(now);
                    }
                    let intro = p.intro_armed;
                    let live_over = intro
                        || p.bar.open
                        || bar > 0.001
                        || p.menu.open
                        || menu > 0.001
                        || p.shore.open
                        || shore > 0.001
                        || p.toast.open
                        || toast > 0.001
                        || p.veil.open
                        || veil > 0.001;
                    if !live_over && st.shown {
                        st.shown = false;
                        st.drawn_menu = -1.0;
                        unsafe { PostMessageW(p.over_window as HWND, DONE, 0, 0) };
                    }
                    let busy = p.bar.open || bar > 0.001 || intro;
                    let urgent = intro || (p.bar.open && (p.edited || bar < 0.999)) || (!p.bar.open && bar > 0.001);
                    let lively = st.moving || intro || st.resized.elapsed() < Duration::from_millis(700) || veil > 0.001;
                    let buried = intro && p.intro.is_some() && p.intro_clock + p.skip < 1.3 && st.sized_first.is_some();
                    let due = !p.paused && !buried && (p.strip_dirty || lively || (!still && st.tick.elapsed() >= beat));
                    let strip = due.then(|| {
                        let same = !p.strip_dirty;
                        p.strip_dirty = false;
                        Back {
                            same,
                            icons: used(&p.strip, icons),
                            scene: p.strip.clone(),
                            size: p.strip_size,
                            bands: p.bands.clone(),
                            lamp: p.lamp,
                            scale: p.scale,
                            tilt: p.tilt,
                            thick: veil,
                        }
                    });
                    let wanted = (live_over && (urgent || p.menu_dirty || p.shore_dirty || menu != st.drawn_menu || shore != st.drawn_shore || toast + veil * 2.0 != st.drawn_extra))
                        || (strip.is_some() && (p.bar.open || !p.cards.is_empty() || st.masked || shore > 0.001 || (p.sheet && menu > 0.001)));
                    let over = wanted.then(|| {
                        let same = !busy && !p.menu_dirty && !p.shore_dirty && menu == st.drawn_menu && shore == st.drawn_shore && toast + veil * 2.0 == st.drawn_extra;
                        p.menu_dirty = false;
                        p.shore_dirty = false;
                        p.edited = false;
                        let mut list = used(&p.bar_scene, icons);
                        list.extend(used(&p.menu_scene, icons));
                        list.extend(used(&p.shore_scene, icons));
                        for sign in [crate::lucide::key(&p.veil_icon), crate::lucide::key("search"), crate::strip::MARK_DOT, crate::strip::MARK_RING] {
                            if let Some(icon) = icons.get(&sign) {
                                list.push((sign, icon.clone()));
                            }
                        }
                        Over {
                            same,
                            bar,
                            menu,
                            text: p.text.clone(),
                            chosen: p.chosen,
                            caret: p.caret,
                            mark: p.mark,
                            rows: p.bar_rows,
                            list: p.bar_scene.clone(),
                            icons: list,
                            scene: p.menu_scene.clone(),
                            size: p.over_size,
                            scale: p.scale,
                            anchor: anchor_of(p),
                            shore,
                            shore_scene: p.shore_scene.clone(),
                            cards: p.cards.clone(),
                            shade: p.shade.clone(),
                            live: live_over,
                            toast,
                            toast_scene: p.toast_scene.clone(),
                            veil,
                            rising: p.veil.open,
                            veil_text: p.veil_text.clone(),
                            veil_icon: p.veil_icon.clone(),
                            rest: p.rest.clone(),
                            stage: p.stage,
                            shore_right: p.shore_right,
                            sheet: p.sheet,
                            find: p.find,
                            found: p.found,
                            intro: match p.intro {
                                Some(_) if p.intro_armed && cfg!(debug_assertions) && std::env::var("NISLI_INTRO_AT").is_ok() => {
                                    std::env::var("NISLI_INTRO_AT").ok().and_then(|v| v.parse().ok()).unwrap_or(0.5)
                                }
                                Some(_) if p.intro_armed => (p.intro_clock + p.skip).min(INTRO),
                                None if p.intro_armed => 0.0,
                                _ => -1.0,
                            },
                        }
                    });
                    if strip.is_some() || over.is_some() {
                        jobs.push(Job { id: *id, strip, over });
                    }
                    let rest = if p.paused || still {
                        Duration::from_millis(400)
                    } else {
                        beat.saturating_sub(st.tick.elapsed()).max(Duration::from_millis(1))
                    };
                    nap = nap.min(rest);
                }
                if !jobs.is_empty() || !fresh.is_empty() || !gone.is_empty() {
                    break (jobs, fresh, gone, still);
                }
                guard = WAKE.wait_timeout(guard, nap).unwrap().0;
            }
        };

        let step = seen.elapsed().as_secs_f32();
        seen = Instant::now();
        if !still {
            clock += step.min(0.5);
        }

        if !gone.is_empty() {
            for id in &gone {
                stages.remove(id);
                failed.retain(|f| f != id);
            }
            if let Ok(mut guard) = SHARED.lock() {
                if let Some(s) = guard.as_mut() {
                    s.gone.retain(|id| !gone.contains(id));
                }
            }
            FREED.notify_all();
        }
        for (id, strip, over) in fresh {
            let t0 = Instant::now();
            match (surface(&instance, strip), surface(&instance, over)) {
                (Some(a), Some(b)) => {
                    let mut made = stage(&mut gpu, a, b);
                    made.strip_hwnd = strip;
                    stages.insert(id, made);
                    mark(id);
                    if cfg!(debug_assertions) && std::env::var_os("NISLI_PROF").is_some() {
                        println!("stage made in {:?}", t0.elapsed());
                    }
                }
                _ => failed.push(id),
            }
        }

        for job in jobs {
            let Some(st) = stages.get_mut(&job.id) else {
                continue;
            };
            let whole = job.over.is_some();
            let breathed = job.strip.is_some();
            if let Some(mut back) = job.strip {
                gpu.learn(std::mem::take(&mut back.icons));
                let dt = st.tick.elapsed().as_secs_f32().min(0.05);
                st.tick = Instant::now();
                let snap = st.sized != back.size;
                st.sized = back.size;
                if snap {
                    st.resized = Instant::now();
                }
                let (scene, still) = settle(&back.scene, &mut st.live, dt, snap);
                let pull = 1.0 - (-dt * 12.0).exp();
                let gap = (back.lamp[0] - st.lamp[0]).abs() + (back.lamp[1] - st.lamp[1]).abs();
                st.lamp = if gap > 0.5 && !snap {
                    [st.lamp[0] + (back.lamp[0] - st.lamp[0]) * pull, st.lamp[1] + (back.lamp[1] - st.lamp[1]) * pull]
                } else {
                    back.lamp
                };
                st.moving = still || (gap > 0.5 && !snap);
                let clear = wgpu::Color { r: BASE[0] as f64, g: BASE[1] as f64, b: BASE[2] as f64, a: 1.0 };
                let want = ((back.size.0 / 2).max(2), (back.size.1 / 2).max(2));
                let mut fresh_fog = false;
                if st.fog.as_ref().is_none_or(|f| f.size.0 < want.0 || f.size.1 < want.1 || f.size.0 > want.0 + 640 || f.size.1 > want.1 + 640) {
                    let cap = ((want.0 + 191) / 192 * 192, (want.1 + 191) / 192 * 192);
                    st.fog = Some(haze(&gpu.device, format, cap, &blit, &st.strip.view, &st.over.view, &sampler));
                    fresh_fog = true;
                }
                let th = theme_at(back.tilt);
                let tint = self::warm();
                let data: [f32; 20] = [
                    want.0 as f32,
                    want.1 as f32,
                    clock,
                    back.scale.max(0.5),
                    th.deep[0],
                    th.deep[1],
                    th.deep[2],
                    self::mist(),
                    th.fog[0],
                    th.fog[1],
                    th.fog[2],
                    1.0,
                    st.lamp[0] / back.size.0.max(1) as f32,
                    st.lamp[1] / back.size.1.max(1) as f32,
                    0.8,
                    back.thick,
                    tint[0],
                    tint[1],
                    tint[2],
                    1.0,
                ];
                gpu.queue.write_buffer(&air, 0, bytemuck::cast_slice(&data));
                st.air = data;
                st.wide = whole;
                let fog = st.fog.as_ref().unwrap();
                breathe(&gpu, &fog.view, &mist, &air_bind, fog.size, (!whole && !fresh_fog).then_some(back.bands.as_slice()));
                if !gpu.draw(&mut st.strip, back.size, clear, &scene, Some((&blit, &fog.bind, &back.bands)), &[], &[], &[], back.same && !still && !snap) {
                    mark(job.id);
                } else if st.sized_first.is_none() {
                    st.sized_first = Some(Instant::now());
                    let owner = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetParent(st.strip_hwnd as HWND) };
                    unsafe { PostMessageW(owner, PAINTED, 0, 0) };
                    if cfg!(debug_assertions) && std::env::var_os("NISLI_PROF").is_some() {
                        println!("first frame {:?} after stage", st.born.elapsed());
                    }
                }
            }

            let Some(mut over) = job.over else {
                continue;
            };
            if !st.shown && over.live {
                st.shown = true;
                st.last = Instant::now();
                st.tall = None;
            }
            gpu.learn(std::mem::take(&mut over.icons));
            let k = over.scale;
            let goal = bar_box(over.anchor, k, over.rows);
            let step = st.last.elapsed().as_secs_f32().min(0.05);
            st.last = Instant::now();
            let now_tall = match st.tall {
                Some(t) => t + (goal.h - t) * (1.0 - (-step * 22.0).exp()),
                None => goal.row,
            };
            st.tall = Some(now_tall);
            let mut scene = Scene::default();
            if over.bar > 0.001 {
                let z = over.bar;
                let grown =
                    if goal.h > goal.row + 0.5 { ((now_tall - goal.row) / (goal.h - goal.row)).clamp(0.0, 1.0) } else { 0.0 };
                if !over.find {
                    scene.quads.push(Quad {
                        rect: [0.0, 0.0, over.size.0 as f32, over.size.1 as f32],
                        fill: [0.03, 0.045, 0.07, 0.56 * z],
                        ..Default::default()
                    });
                }
                scene.quads.push(Quad {
                    rect: [goal.x, goal.y + 6.0 * k, goal.w, now_tall],
                    fill: [0.0, 0.0, 0.0, 0.6 * z],
                    radius: 20.0 * k,
                    soft: 34.0 * k,
                    ..Default::default()
                });
                scene.quads.push(Quad {
                    rect: [goal.x, goal.y, goal.w, now_tall],
                    fill: tone(RAISED, 0.985 * z),
                    line: white(0.14 * z),
                    radius: 20.0 * k,
                    border: 1.0,
                    ..Default::default()
                });
                let show = z * z * grown * grown;
                for quad in &over.list.quads {
                    let mut quad = *quad;
                    quad.fill[3] *= show;
                    quad.line[3] *= show;
                    scene.quads.push(quad);
                }
                for label in &over.list.labels {
                    let mut label = label.clone();
                    label.color[3] = (label.color[3] as f32 * show) as u8;
                    scene.labels.push(label);
                }
                if show > 0.6 {
                    scene.pictures.extend(over.list.pictures.iter().copied());
                }
                let empty = over.text.is_empty();
                let left = goal.x + 44.0 * k;
                let tally = if over.find && !empty {
                    if over.found.1 > 0 { format!("{} of {}", over.found.0, over.found.1) } else { "No matches".to_string() }
                } else {
                    String::new()
                };
                let tail = if tally.is_empty() { 0.0 } else { (tally.chars().count() as f32 * 7.2 + 22.0) * k };
                let room = (goal.w - 60.0 * k - tail).max(0.0);
                if !tally.is_empty() {
                    let hue = warm();
                    let mut ink = if over.found.1 > 0 { DIM } else { [(hue[0] * 255.0) as u8, (hue[1] * 255.0) as u8, (hue[2] * 255.0) as u8, 255] };
                    ink[3] = (ink[3] as f32 * z) as u8;
                    scene.labels.push(Label {
                        text: tally,
                        x: goal.x + goal.w - 16.0 * k,
                        y: goal.line,
                        size: 12.0 * k,
                        color: ink,
                        width: tail,
                        side: 4,
                        ..Default::default()
                    });
                }
                let mut color = if empty { FAINT } else { INK };
                color[3] = (z * 255.0) as u8;
                let mut label = Label {
                    text: if empty { if over.find { "Find on this page".to_string() } else { HINT.to_string() } } else { over.text.clone() },
                    x: left,
                    y: goal.line,
                    size: 14.5 * k,
                    color,
                    width: if empty { room } else { 24000.0 },
                    clip: room,
                    ..Default::default()
                };
                let stops = if empty { vec![(0, 0.0)] } else { gpu.stops(&label) };
                let spot = |at: usize| stops.iter().rev().find(|s| s.0 <= at).map(|s| s.1).unwrap_or(0.0);
                let full = stops.last().map(|s| s.1).unwrap_or(0.0);
                let end = over.text.len();
                let caret = spot(over.caret.min(end));
                let pad = 14.0 * k;
                let mut scroll = st.scroll;
                if over.chosen || empty {
                    scroll = 0.0;
                } else {
                    if caret - scroll > room - pad {
                        scroll = caret - room + pad;
                    }
                    if caret - scroll < pad {
                        scroll = caret - pad;
                    }
                    scroll = scroll.min(full - room + pad).max(0.0);
                }
                st.scroll = scroll;
                label.shift = scroll;
                if st.told.1 != scroll || st.told.0 != over.text {
                    st.told = (over.text.clone(), scroll);
                    let list: Vec<(usize, f32)> = stops.iter().map(|s| (s.0, left + s.1 - scroll)).collect();
                    if let Ok(mut guard) = SHARED.lock() {
                        if let Some(pane) = guard.as_mut().and_then(|s| s.panes.get_mut(&job.id)) {
                            pane.stops = list;
                        }
                    }
                }
                let span = if over.chosen {
                    Some((0, end))
                } else {
                    over.mark.map(|m| (m.min(over.caret).min(end), m.max(over.caret).min(end))).filter(|(a, b)| a != b)
                };
                if let Some((from, to)) = span.filter(|_| !empty) {
                    let x0 = (spot(from) - scroll).clamp(0.0, room);
                    let x1 = (spot(to) - scroll).clamp(0.0, room);
                    scene.quads.push(Quad {
                        rect: [left + x0 - 2.0 * k, goal.line - 12.0 * k, x1 - x0 + 4.0 * k, 24.0 * k],
                        fill: [0.33, 0.47, 0.8, 0.55 * z],
                        radius: 5.0 * k,
                        ..Default::default()
                    });
                }
                if !over.chosen || empty {
                    let blink = 0.55 + 0.45 * (gpu.start.elapsed().as_secs_f32() * 5.2).cos();
                    scene.quads.push(Quad {
                        rect: [left + (caret - scroll).clamp(0.0, room) + 1.0 * k, goal.line - 10.0 * k, 1.6 * k, 20.0 * k],
                        fill: tone(warm(), z * blink),
                        ..Default::default()
                    });
                }
                scene.labels.push(label);
                let mut glass = DIM;
                glass[3] = color[3];
                let side = (16.0 * k).round();
                scene.pictures.push(Picture {
                    key: crate::lucide::key("search"),
                    rect: [(goal.x + 16.0 * k).round(), (goal.line - side / 2.0).round(), side, side],
                    tint: glass,
                    ..Default::default()
                });
            }
            if over.menu > 0.001 {
                let m = if over.bar > 0.001 { 1.0 } else { over.menu };
                for quad in &over.scene.quads {
                    let mut quad = *quad;
                    quad.fill[3] *= m;
                    quad.line[3] *= m;
                    scene.quads.push(quad);
                }
                for label in &over.scene.labels {
                    let mut label = label.clone();
                    label.color[3] = (label.color[3] as f32 * m) as u8;
                    scene.labels.push(label);
                }
                if m > 0.6 {
                    scene.pictures.extend(over.scene.pictures.iter().copied());
                }
            }
            if over.shore > 0.001 {
                let z = over.shore;
                let slide = if over.shore_right { -6.0 } else { 6.0 } * k * (1.0 - z);
                for quad in &over.shore_scene.quads {
                    let mut quad = *quad;
                    quad.fill[3] *= z;
                    quad.line[3] *= z;
                    scene.quads.push(quad);
                }
                for label in &over.shore_scene.labels {
                    let mut label = label.clone();
                    label.x += slide;
                    label.color[3] = (label.color[3] as f32 * z * z) as u8;
                    scene.labels.push(label);
                }
                for picture in &over.shore_scene.pictures {
                    let mut picture = *picture;
                    if picture.tint[3] > 0 {
                        picture.tint[3] = (picture.tint[3] as f32 * z) as u8;
                    }
                    scene.pictures.push(picture);
                }
            }
            if over.bar <= 0.001 && over.menu <= 0.001 {
                scene.quads.extend(over.rest.quads.iter().copied());
                scene.labels.extend(over.rest.labels.iter().cloned());
            }
            let veiled = over.veil > 0.001;
            if veiled {
                let z = over.veil;
                let grow = if over.rising { 0.94 + 0.06 * z } else { 1.06 - 0.06 * z };
                let size = ((over.size.0 as f32 * 0.064).clamp(40.0 * k, 80.0 * k) * grow / 2.0).round() * 2.0;
                let mut color = INK;
                color[3] = (z * z * 255.0) as u8;
                let lift = if over.rising { (1.0 - z) * 14.0 * k } else { (z - 1.0) * 10.0 * k };
                let mid = over.size.1 as f32 / 2.0 + lift;
                let sign = crate::lucide::key(&over.veil_icon);
                if gpu.ids.contains_key(&sign) {
                    let side = (size * 0.64 / 2.0).round() * 2.0;
                    let w = warm();
                    scene.pictures.push(Picture {
                        key: sign,
                        rect: [((over.size.0 as f32 - side) / 2.0).round(), (mid - size * 0.62 - side).round(), side, side],
                        tint: [(w[0] * 255.0) as u8, (w[1] * 255.0) as u8, (w[2] * 255.0) as u8, color[3]],
                        ..Default::default()
                    });
                }
                scene.labels.push(Label {
                    text: over.veil_text.clone(),
                    x: over.size.0 as f32 / 2.0,
                    y: mid + size * 0.18,
                    size,
                    color,
                    width: over.size.0 as f32,
                    face: 1,
                    side: 3,
                    ..Default::default()
                });
            }
            if over.toast > 0.001 {
                let z = over.toast;
                let dy = 12.0 * k * (1.0 - z);
                for quad in &over.toast_scene.quads {
                    let mut quad = *quad;
                    quad.rect[1] += dy;
                    quad.fill[3] *= z;
                    quad.line[3] *= z;
                    scene.quads.push(quad);
                }
                for label in &over.toast_scene.labels {
                    let mut label = label.clone();
                    label.y += dy;
                    label.color[3] = (label.color[3] as f32 * z) as u8;
                    scene.labels.push(label);
                }
            }
            let mut corners: Vec<[u32; 4]> = Vec::new();
            let mut holes: Vec<Quad> = Vec::new();
            if over.intro >= 0.0 {
                let t = over.intro;
                let (w, h) = (over.size.0 as f32, over.size.1 as f32);
                let ease = |a: f32, b: f32| {
                    let x = ((t - a) / (b - a)).clamp(0.0, 1.0);
                    x * x * (3.0 - 2.0 * x)
                };
                let part = {
                    let x = ((t - 1.4) / 1.7).clamp(0.0, 1.0);
                    0.5 - 0.5 * (std::f32::consts::PI * x).cos()
                };
                corners.push([0, 0, over.size.0, over.size.1]);
                let appear = {
                    let x = (t / 0.5).clamp(0.0, 1.0);
                    1.0 - (1.0 - x).powi(3)
                };
                if appear < 1.0 {
                    holes.push(Quad { rect: [-8.0, -8.0, w + 16.0, h + 16.0], fill: [0.0, 0.0, 0.0, 1.0 - appear], ..Default::default() });
                }
                if part > 0.0 {
                    let reach = (w * w + h * h).sqrt();
                    let soft = reach * 0.16;
                    let rx = part * (w * 0.5 + soft * 2.2) * 1.18;
                    let ry = part * (h * 0.5 + soft * 2.2) * 1.18;
                    holes.push(Quad {
                        rect: [w / 2.0 - rx, h / 2.0 - ry, rx * 2.0, ry * 2.0],
                        fill: [0.0, 0.0, 0.0, 1.0],
                        radius: rx.min(ry),
                        soft: soft * (1.0 - 0.45 * part),
                        wisp: true,
                        ..Default::default()
                    });
                }
                let gone = ease(1.2, 1.7);
                let ignite = ease(0.28, 0.78);
                let ring = ease(0.45, 1.1);
                let hue = warm();
                let mid = (w / 2.0, h / 2.0 - 24.0 * k);
                let lamp = (w.min(h) * 0.62) * (0.7 + 0.3 * ignite) * (1.0 + 0.25 * gone);
                scene.quads.push(Quad {
                    rect: [mid.0 - lamp / 2.0, mid.1 - lamp / 2.0, lamp, lamp],
                    fill: [hue[0], hue[1], hue[2], 0.16 * ignite * (1.0 - gone)],
                    radius: lamp / 2.0,
                    soft: lamp * 0.42,
                    ..Default::default()
                });
                scene.quads.push(Quad {
                    rect: [-4.0, -4.0, w + 8.0, h + 8.0],
                    fill: [0.01, 0.015, 0.025, 0.22 * (1.0 - ease(0.0, 0.7)) * (1.0 - part)],
                    ..Default::default()
                });
                let grow = 0.9 + 0.1 * ring + 0.08 * gone + 0.06 * (1.0 - appear);
                let side = ((w.min(h) * 0.16).clamp(72.0 * k, 150.0 * k) * grow / 2.0).round() * 2.0;
                let lift = -16.0 * k * gone;
                let box_ = [(mid.0 - side / 2.0).round(), (mid.1 - side / 2.0 + lift).round(), side, side];
                let halo = side * (0.75 + 0.5 * (1.0 - ignite)) * (1.0 + 0.4 * gone);
                scene.quads.push(Quad {
                    rect: [mid.0 - halo / 2.0, mid.1 - halo / 2.0 + lift, halo, halo],
                    fill: [hue[0], hue[1], hue[2], 0.30 * ignite * (1.0 - gone) * (0.85 + 0.15 * (t * 7.0).sin())],
                    radius: halo / 2.0,
                    soft: halo * 0.38,
                    ..Default::default()
                });
                let dot_a = ((255.0 * ignite * (1.0 - gone)) as u8).max(1);
                let ring_a = ((240.0 * ring * (1.0 - gone)) as u8).max(1);
                if gpu.ids.contains_key(&crate::strip::MARK_RING) {
                    scene.pictures.push(Picture { key: crate::strip::MARK_RING, rect: box_, tint: [236, 240, 245, ring_a], ..Default::default() });
                }
                if gpu.ids.contains_key(&crate::strip::MARK_DOT) {
                    let bloom = 1.0 + 0.35 * (1.0 - ignite);
                    let ds = (side * bloom / 2.0).round() * 2.0;
                    scene.pictures.push(Picture {
                        key: crate::strip::MARK_DOT,
                        rect: [(mid.0 - ds / 2.0).round(), (mid.1 - ds / 2.0 + lift).round(), ds, ds],
                        tint: [(hue[0] * 255.0) as u8, (hue[1] * 255.0) as u8, (hue[2] * 255.0) as u8, dot_a],
                        ..Default::default()
                    });
                }
                let size = (side * 0.5).round();
                let word = Label { text: "nisli".to_string(), x: 0.0, y: 0.0, size, color: INK, width: w, face: 1, ..Default::default() };
                let stops = gpu.stops(&word);
                let full = stops.last().map(|s| s.1).unwrap_or(size * 2.2);
                let left = mid.0 - full / 2.0;
                let base = mid.1 + side * 0.5 + size * 0.95 + lift;
                for (n, c) in "nisli".chars().enumerate() {
                    let at = 0.7 + n as f32 * 0.085;
                    let z = ease(at, at + 0.38) * (1.0 - gone);
                    let x = stops.iter().find(|s| s.0 == n).map(|s| s.1).unwrap_or(n as f32 * size * 0.5);
                    let mut color = INK;
                    color[3] = ((z * 245.0) as u8).max(1);
                    scene.labels.push(Label {
                        text: c.to_string(),
                        x: (left + x).round(),
                        y: (base + (1.0 - z) * 14.0 * k).round(),
                        size,
                        color,
                        width: size * 2.0,
                        face: 1,
                        ..Default::default()
                    });
                }
            }

            let wide = (232.0 * k).round();
            let reach = wide * 1.3 + 44.0 * k;
            let shore = (over.shore > 0.001 && !veiled).then(|| if over.shore_right { over.size.0 as f32 - reach } else { reach });
            for card in over.cards.iter().filter(|_| over.intro < 0.0) {
                let r = card[4].ceil() as u32 + 2;
                let (x0, y0) = (card[0].max(0.0) as u32, card[1].max(0.0) as u32);
                let (x1, y1) = (((card[0] + card[2]) as u32).saturating_sub(r), ((card[1] + card[3]) as u32).saturating_sub(r));
                if veiled {
                    corners.push([x0, y0, card[2] as u32, card[3] as u32]);
                } else {
                    for spot in [[x0, y0, r, r], [x1, y0, r, r], [x0, y1, r, r], [x1, y1, r, r]] {
                        let clear = match shore {
                            Some(limit) if over.shore_right => ((spot[0] + r) as f32) < limit,
                            Some(limit) => spot[0] as f32 > limit,
                            None => true,
                        };
                        if clear {
                            corners.push(spot);
                        }
                    }
                }
                let mut rect = [card[0], card[1], card[2], card[3]];
                if let Some(limit) = shore {
                    if over.shore_right {
                        rect[2] = rect[2].min(limit - rect[0]);
                    } else {
                        let cut = (limit - rect[0]).clamp(0.0, rect[2]);
                        rect[0] += cut;
                        rect[2] -= cut;
                    }
                }
                if rect[2] > 1.0 {
                    holes.push(Quad { rect, fill: [0.0, 0.0, 0.0, 1.0 - 0.95 * over.veil], radius: card[4], ..Default::default() });
                }
            }
            if veiled && over.cards.is_empty() {
                let s = over.stage;
                corners.push([s[0].max(0.0) as u32, s[1].max(0.0) as u32, s[2].max(0.0) as u32, s[3].max(0.0) as u32]);
                holes.push(Quad { rect: s, fill: [0.0, 0.0, 0.0, 1.0 - 0.97 * over.veil], ..Default::default() });
            }
            if over.shore > 0.001 && !veiled {
                let z = over.shore;
                let (w, h) = (over.size.0 as f32, over.size.1 as f32);
                let top = over.stage[1].max(0.0);
                let soft = wide * 0.42;
                let mid = wide * 0.875;
                let slide = (1.0 - z) * wide * 0.5;
                let span = reach + soft * 2.0 - mid + slide;
                if over.shore_right {
                    corners.push([(w - reach).max(0.0) as u32, top as u32, reach as u32, (h - top).max(0.0) as u32]);
                    holes.push(Quad { rect: [w - reach - soft * 2.0, top - soft * 2.0, span, h + soft * 4.0], fill: [0.0, 0.0, 0.0, 1.0], soft, wisp: true, ..Default::default() });
                } else {
                    corners.push([0, top as u32, reach as u32, (h - top).max(0.0) as u32]);
                    holes.push(Quad { rect: [mid - slide, top - soft * 2.0, span, h + soft * 4.0], fill: [0.0, 0.0, 0.0, 1.0], soft, wisp: true, ..Default::default() });
                }
                holes.push(Quad { rect: [-4.0, top, w + 8.0, h], fill: [0.0, 0.0, 0.0, 1.0 - z], ..Default::default() });
            }
            let mut trims: Vec<Quad> = Vec::new();
            if over.sheet && over.menu > 0.001 && !veiled {
                let s = over.stage;
                let (w, h) = (over.size.0 as f32, over.size.1 as f32);
                corners.push([s[0].max(0.0) as u32, s[1].max(0.0) as u32, s[2].max(0.0) as u32, s[3].max(0.0) as u32]);
                holes.push(Quad { rect: [s[0] - 2.0, s[1] - 2.0, s[2] + 4.0, s[3] + 4.0], fill: [0.0, 0.0, 0.0, 1.0 - over.menu], ..Default::default() });
                let solid = [0.0, 0.0, 0.0, 1.0];
                trims.push(Quad { rect: [-2.0, -2.0, w + 4.0, s[1] + 2.0], fill: solid, ..Default::default() });
                trims.push(Quad { rect: [-2.0, s[1] + s[3], w + 4.0, h], fill: solid, ..Default::default() });
                if over.shore <= 0.001 || over.shore_right {
                    trims.push(Quad { rect: [-2.0, s[1], s[0] + 2.0, s[3]], fill: solid, ..Default::default() });
                }
                if over.shore <= 0.001 || !over.shore_right {
                    trims.push(Quad { rect: [s[0] + s[2], s[1], w, s[3]], fill: solid, ..Default::default() });
                }
            }
            let skip = if veiled { over.cards.len().min(over.shade.len()) } else { 0 };
            let mut dims: Vec<Quad> = if (over.sheet && over.menu > 0.001 && !veiled) || shore.is_some() { Vec::new() } else { over.shade[skip..].to_vec() };
            if over.intro >= 0.0 {
                dims.clear();
            }
            if over.shore > 0.001 && !veiled {
                let (w, h) = (over.size.0 as f32, over.size.1 as f32);
                let soft = wide * 0.86;
                let near = wide * 0.34;
                let far = w + h + soft * 4.0;
                let top = over.stage[1] - soft * 2.0;
                dims.push(Quad { rect: [if over.shore_right { w - reach - 4.0 } else { -4.0 }, over.stage[1] - 4.0, reach + 8.0, h + 8.0], fill: [st.air[8], st.air[9], st.air[10], 0.2], ..Default::default() });
                dims.push(Quad { rect: [if over.shore_right { w - near } else { near - far }, top, far, h + soft * 4.0], fill: [0.012, 0.02, 0.036, 0.7], soft, ..Default::default() });
            }
            let under = match (&st.fog, corners.is_empty()) {
                (Some(fog), false) => Some((&blit, &fog.bind_over, corners.as_slice())),
                _ => None,
            };
            if under.is_none() {
                holes.clear();
            } else if !st.wide || !breathed {
                if let Some(fog) = &st.fog {
                    st.air[2] = clock;
                    gpu.queue.write_buffer(&air, 0, bytemuck::cast_slice(&st.air));
                    breathe(&gpu, &fog.view, &mist, &air_bind, fog.size, None);
                    st.wide = true;
                }
            }
            if gpu.draw(&mut st.over, over.size, wgpu::Color::TRANSPARENT, &scene, under, &dims, &holes, &trims, over.same) {
                if over.intro > 0.0 && std::env::var_os("NISLI_PROF").is_some() {
                    let gap = st.last_over.elapsed().as_secs_f32() * 1000.0;
                    if gap > 20.0 {
                        println!("intro hitch {gap:.0} ms at t={:.2}", over.intro);
                    }
                }
                st.last_over = Instant::now();
                if over.intro >= 0.0 && !st.told_intro {
                    st.told_intro = true;
                    let owner = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetParent(st.strip_hwnd as HWND) };
                    unsafe { PostMessageW(owner, PAINTED, 1, 0) };
                }
                st.drawn_menu = over.menu;
                st.drawn_shore = over.shore;
                st.drawn_extra = over.toast + over.veil * 2.0;
                st.masked = !over.cards.is_empty() || over.shore > 0.001;
                if !over.same {
                    gpu.atlas.trim();
                    gpu.epoch += 1;
                }
            }
        }
    }
}
