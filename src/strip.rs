use crate::block;
use crate::cmd::{self, Cmd};
use crate::lucide;
use crate::paint::{self, DIM, FAINT, INK, Label, Picture, Quad, Scene, Slot, tone, warm, white};
use crate::{overlay, shell, store, tip};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, ScreenToClient};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

const WM_MOUSELEAVE: u32 = 0x02A3;
pub const MARK: u64 = 0x6e69736c69;
pub const MARK_DOT: u64 = 0x6e69736c6901;
pub const MARK_RING: u64 = 0x6e69736c6902;
pub const SOFT: [u8; 4] = [214, 221, 231, 255];
const DOZE: [u8; 4] = [165, 173, 186, 255];
pub const HAZE: [u8; 4] = [168, 178, 192, 255];
const TINTS: [[f32; 3]; 6] =
    [[0.33, 0.45, 0.66], [0.52, 0.41, 0.64], [0.3, 0.53, 0.5], [0.66, 0.49, 0.33], [0.62, 0.39, 0.43], [0.4, 0.54, 0.36]];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum RailHit {
    Space(usize),
    EditSpace(usize),
    NewSpace,
    Mark(usize),
    Kid(usize, usize),
    More(usize),
    Exts,
    Ext(usize),
    Down,
    Mem,
    Gear,
    Keep,
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Hit {
    #[default]
    None,
    Logo,
    Back,
    Forward,
    Reload,
    Tab(usize),
    Close(usize),
    New,
    Divider,
    RailEdge,
    Pill,
    Star,
    Lock,
    Zoom,
    Min,
    Max,
    Shut,
    Tile(usize),
    Ask,
    Rail(RailHit),
    RailArea,
    PaneAddr(usize),
    PaneSwap(usize),
    PaneSolo(usize),
    PaneShut(usize),
}

pub enum Spot {
    Exts,
    More,
    Mark(usize),
}

struct Zone {
    hit: Hit,
    rect: [f32; 4],
    tip: String,
}

pub struct RailZone {
    pub hit: RailHit,
    pub rect: [f32; 4],
    pub tip: String,
}

struct Drag {
    id: u32,
    grab: f32,
    from: (f32, f32),
    x: f32,
    moved: bool,
}

#[derive(Default)]
struct Strip {
    hover: Hit,
    down: Hit,
    tracking: bool,
    zones: Vec<Zone>,
    grip: f32,
    drag: Option<Drag>,
    slots: Vec<(usize, f32, f32, bool)>,
    scale: f32,
    shape: (bool, u32, u32, usize),
    lead: f32,
    sizing: bool,
    edge: bool,
    guide: Option<f32>,
    folds: Vec<String>,
    wheel: i32,
}

thread_local! {
    static STRIPS: RefCell<HashMap<isize, Strip>> = RefCell::new(HashMap::new());
    static MISSED: RefCell<HashSet<u64>> = RefCell::new(HashSet::new());
    static RAIL: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
}

fn st<R>(f: impl FnOnce(&mut Strip) -> R) -> R {
    let id = shell::window() as isize;
    STRIPS.with(|m| f(m.borrow_mut().entry(id).or_default()))
}

pub fn forget(window: HWND) {
    STRIPS.with(|m| m.borrow_mut().remove(&(window as isize)));
}

pub struct TabView {
    pub id: u32,
    pub title: String,
    pub loading: bool,
    pub icon: u64,
    pub pinned: bool,
    pub muted: bool,
    pub asleep: bool,
    pub home: bool,
    pub other: bool,
    pub host: String,
    pub url: String,
    pub pane: u8,
}

pub struct SpaceView {
    pub name: String,
    pub icon: String,
    pub tilt: f32,
}

pub struct PaneView {
    pub tab: usize,
    pub rect: [f32; 4],
    pub lit: bool,
}

pub struct View {
    pub tabs: Vec<TabView>,
    pub active: usize,
    pub back: bool,
    pub forward: bool,
    pub loading: bool,
    pub home: bool,
    pub url: String,
    pub width: f32,
    pub height: f32,
    pub scale: f32,
    pub maximized: bool,
    pub spaces: Vec<SpaceView>,
    pub space: usize,
    pub mark: Option<usize>,
    pub asleep: usize,
    pub memory: u32,
    pub cpu: f32,
    pub private: bool,
    pub marked: bool,
    pub zoom: i32,
    pub freed: u32,
    pub panes: Vec<PaneView>,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Side {
    Right,
    Left,
    Row,
}

pub fn side() -> Side {
    match store::setting("rail_side").and_then(|v| v.as_str().map(str::to_string)).as_deref() {
        Some("left") => Side::Left,
        Some("row") => Side::Row,
        _ => Side::Right,
    }
}

pub fn kept() -> bool {
    side() != Side::Row && store::setting("rail_open").and_then(|v| v.as_bool()).unwrap_or(false)
}

fn rows(k: f32) -> f32 {
    (84.0 * k).round()
}

pub fn top(scale: f32) -> i32 {
    (rows(scale) + if side() == Side::Row { (36.0 * scale).round() } else { 0.0 }) as i32
}

pub fn rail(_scale: f32) -> i32 {
    0
}

pub fn rail_scroll(rows: i32) -> bool {
    let (skip, max) = RAIL.get();
    let next = (skip as i32 + rows).clamp(0, max as i32) as usize;
    RAIL.set((next, max));
    next != skip
}

pub fn rail_width(k: f32, wide: bool) -> f32 {
    let open = store::setting("rail_w").and_then(|v| v.as_f64()).map_or(232.0, |v| (v as f32).clamp(180.0, 420.0));
    ((if wide { open } else { 48.0 }) * k).round()
}

pub fn insets(k: f32) -> [i32; 3] {
    let bar = top(k);
    let wide = rail_width(k, kept()) as i32;
    match side() {
        Side::Right => [0, bar, wide],
        Side::Left => [wide, bar, 0],
        Side::Row => [0, bar, 0],
    }
}

pub fn caption(_x: i32, y: i32, k: f32) -> bool {
    y < top(k)
}

pub fn accepts(x: f32, y: f32, width: f32, k: f32) -> bool {
    x >= 0.0 && y >= 0.0 && y < 42.0 * k && x < width - 116.0 * k
}

pub fn lead(scale: f32) -> f32 {
    st(|s| if s.lead > 0.0 { s.lead } else { 58.0 * scale })
}

pub fn folds() -> Vec<String> {
    st(|s| s.folds.clone())
}

pub fn fold(index: usize) {
    let Some(name) = store::marks().get(index).map(|m| m.name.clone()) else {
        return;
    };
    st(|s| match s.folds.iter().position(|f| *f == name) {
        Some(at) => {
            s.folds.remove(at);
        }
        None => s.folds.push(name),
    });
}

fn word(name: &str) -> &str {
    let parts: Vec<&str> = name.split('.').filter(|p| !p.is_empty()).collect();
    let short = ["co", "com", "org", "net", "gov", "ac", "edu"];
    match parts.len() {
        0 => "",
        1 => parts[0],
        n if n > 2 && short.contains(&parts[n - 2]) => parts[n - 3],
        n => parts[n - 2],
    }
}

fn tint_of(name: &str) -> [f32; 3] {
    let word = word(name);
    TINTS[(store::key(word) % TINTS.len() as u64) as usize]
}

pub fn slot_at(x: f32, _y: f32) -> usize {
    st(|s| {
        let pins = s.slots.iter().filter(|t| t.3).count();
        s.slots.iter().find(|t| !t.3 && x < t.1 + t.2 / 2.0).map(|t| t.0).unwrap_or_else(|| s.slots.last().map_or(0, |t| t.0 + 1)).max(pins)
    })
}

pub fn create(owner: HWND) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: w!("NisliStrip"),
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            w!("NisliStrip"),
            w!(""),
            WS_CHILD | WS_VISIBLE | WS_CLIPSIBLINGS,
            0,
            0,
            16,
            16,
            owner,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    }
}

pub fn est(text: &str, size: f32) -> f32 {
    text.chars()
        .map(|c| match c {
            'i' | 'l' | 'j' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.3,
            't' | 'f' | 'r' | 'I' | ' ' => 0.38,
            'm' | 'w' | 'M' | 'W' | '@' => 0.86,
            c if c.is_uppercase() => 0.67,
            c if c.is_ascii_digit() => 0.6,
            _ => 0.56,
        })
        .sum::<f32>()
        * size
}

pub fn tone_u8(c: [f32; 3]) -> [u8; 4] {
    [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]
}

pub fn faded(mut c: [u8; 4], a: f32) -> [u8; 4] {
    c[3] = (c[3] as f32 * a) as u8;
    c
}

pub fn ico(scene: &mut Scene, name: &str, cx: f32, cy: f32, size: f32, color: [u8; 4], slot: u32, side: u8) {
    let s = size.round();
    scene.pictures.push(Picture { key: lucide::key(name), rect: [(cx - s / 2.0).round(), (cy - s / 2.0).round(), s, s], slot, side, tint: color });
}

fn load(key: u64) {
    if !MISSED.with(|m| m.borrow().contains(&key)) && !store::load_icon(key) {
        MISSED.with(|m| m.borrow_mut().insert(key));
    }
}

pub fn site(scene: &mut Scene, key: u64, name: &str, cx: f32, cy: f32, side: f32, slot: u32) {
    let s = side.round();
    let rect = [(cx - s / 2.0).round(), (cy - s / 2.0).round(), s, s];
    if key != 0 && paint::has_icon(key) {
        scene.pictures.push(Picture { key, rect, slot, ..Default::default() });
        return;
    }
    let word = word(name);
    match word.chars().find(|c| c.is_alphanumeric()) {
        Some(letter) => {
            let tint = tint_of(name);
            scene.quads.push(Quad { rect, fill: tone(tint, 1.0), radius: (s * 0.28).round(), slot, ..Default::default() });
            scene.labels.push(Label {
                text: letter.to_uppercase().to_string(),
                x: rect[0] + s / 2.0,
                y: rect[1] + s / 2.0,
                size: (s * 0.6).round(),
                color: INK,
                width: s * 2.0,
                bold: true,
                slot,
                side: 3,
                ..Default::default()
            });
        }
        None => ico(scene, "globe", cx, cy, (side * 0.8).round(), DIM, slot, 0),
    }
}

pub fn chip(scene: &mut Scene, tilt: f32, icon: &str, rect: [f32; 4], on: bool, k: f32) {
    let hue = paint::hue() + tilt;
    let (fill, ink) = if on {
        (tone(paint::hsl(hue, 0.52, 0.76), 1.0), tone_u8(paint::hsl(hue, 0.55, 0.12)))
    } else {
        (tone(paint::hsl(hue, 0.46, 0.72), 0.17), tone_u8(paint::hsl(hue, 0.64, 0.82)))
    };
    let radius = (rect[2] * 0.32).round();
    if on {
        scene.quads.push(Quad { rect, fill: tone(paint::hsl(hue, 0.6, 0.7), 0.3), radius, soft: 8.0 * k, ..Default::default() });
    }
    scene.quads.push(Quad { rect, fill, radius, ..Default::default() });
    let name = if lucide::ICONS.iter().any(|(n, _)| *n == icon) { icon } else { "layers" };
    ico(scene, name, rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0, (rect[2] * 0.64 / 2.0).round() * 2.0, ink, 0, 0);
}

struct Build {
    scene: Scene,
    zones: Vec<Zone>,
    k: f32,
    hover: Hit,
    down: Hit,
}

impl Build {
    fn zone(&mut self, hit: Hit, rect: [f32; 4], tip: &str) {
        self.zones.push(Zone { hit, rect, tip: tip.to_string() });
    }

    fn press(&mut self, hit: Hit, rect: [f32; 4], icon: &str, size: f32, on: bool, radius: f32, tip: &str) {
        if on && self.hover == hit {
            self.scene.quads.push(Quad { rect, fill: white(if self.down == hit { 0.2 } else { 0.12 }), radius, ..Default::default() });
        }
        let color = if !on { faded(INK, 0.38) } else if self.hover == hit { INK } else { SOFT };
        ico(&mut self.scene, icon, rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0, size, color, 0, 0);
        if on {
            self.zone(hit, rect, tip);
        }
    }
}

fn hint(name: &str, id: &str) -> String {
    format!("{name}   {}", cmd::keys(id)).trim_end().to_string()
}

fn split_url(url: &str, host: &str) -> (String, String) {
    if host.is_empty() {
        return (url.to_string(), String::new());
    }
    let rest = url.split("://").nth(1).unwrap_or(url).trim_end_matches('/');
    let path = rest.find(['/', '?', '#']).map_or("", |i| &rest[i..]);
    (host.to_string(), path.to_string())
}

#[allow(clippy::too_many_arguments)]
pub fn rail_scene(view: &View, x0: f32, top: f32, bottom: f32, wide: bool, right: bool, hover: Option<RailHit>, folds: &[String], scene: &mut Scene, zones: &mut Vec<RailZone>) {
    let k = view.scale;
    let width = rail_width(k, wide);
    let pad = (8.0 * k).round();
    let row = (32.0 * k).round();
    let gap = (2.0 * k).round();
    let flip = right && wide;
    let round = (9.0 * k).round();
    let item = |y: f32| [x0 + pad, y, width - pad * 2.0, row];
    let icon_x = |box_w: f32, inset: f32| if flip { x0 + width - pad - inset - box_w } else { x0 + pad + inset };
    let text = |scene: &mut Scene, label: &str, y: f32, box_x: f32, box_w: f32, color: [u8; 4], bold: bool, face: u8, trail: f32| {
        if !wide || label.is_empty() {
            return;
        }
        let space = (11.0 * k).round();
        let (x, w, side) = if flip {
            (box_x - space, box_x - space - (x0 + pad + 8.0 * k + trail), 4)
        } else {
            (box_x + box_w + space, x0 + width - pad - 8.0 * k - trail - (box_x + box_w + space), 0)
        };
        scene.labels.push(Label { text: label.to_string(), x, y: y + row / 2.0, size: (if face == 2 { 11.5 } else { 13.5 }) * k, color, width: w.max(1.0), bold, face, side, ..Default::default() });
    };
    let back = |scene: &mut Scene, rect: [f32; 4], on: bool, hot: bool| {
        if on {
            scene.quads.push(Quad { rect, fill: white(0.13), radius: round, ..Default::default() });
        } else if hot {
            scene.quads.push(Quad { rect, fill: white(0.08), radius: round, ..Default::default() });
        }
    };
    let rule = |scene: &mut Scene, y: f32| {
        scene.quads.push(Quad { rect: [x0 + pad + 6.0 * k, y + (7.0 * k).round(), width - pad * 2.0 - 12.0 * k, 1.0], fill: white(0.13), ..Default::default() });
        y + (15.0 * k).round()
    };
    let chip_w = (22.0 * k).round();
    let fav_w = (18.0 * k).round();
    let inset = (5.0 * k).round();
    let mut y = top + pad;
    if view.private {
        let rect = item(y);
        let bx = icon_x(chip_w, inset);
        if wide {
            scene.quads.push(Quad { rect, fill: white(0.13), radius: round, ..Default::default() });
        }
        chip(scene, 80.0, "moon-star", [bx, y + inset, chip_w, chip_w], true, k);
        text(scene, "Private", y, bx, chip_w, INK, true, 0, 0.0);
        zones.push(RailZone { hit: RailHit::Space(0), rect, tip: "Nothing here is kept after you close the window".to_string() });
        y += row;
    } else {
        for (i, space) in view.spaces.iter().enumerate() {
            let rect = item(y);
            let on = i == view.space;
            let hot = hover == Some(RailHit::Space(i)) || hover == Some(RailHit::EditSpace(i));
            back(scene, rect, on, hot);
            let bx = icon_x(chip_w, inset);
            chip(scene, space.tilt, &space.icon, [bx, y + inset, chip_w, chip_w], on, k);
            let trail = if wide && hot { 24.0 * k } else { 0.0 };
            text(scene, &space.name, y, bx, chip_w, if on { INK } else { SOFT }, on, 0, trail);
            if wide && hot {
                let ex = if flip { x0 + pad + inset } else { x0 + width - pad - inset - chip_w };
                let edit = [ex, y + inset, chip_w, chip_w];
                let lit = hover == Some(RailHit::EditSpace(i));
                if lit {
                    scene.quads.push(Quad { rect: edit, fill: white(0.16), radius: (7.0 * k).round(), ..Default::default() });
                }
                ico(scene, "ellipsis", ex + chip_w / 2.0, y + row / 2.0, 14.0 * k, if lit { INK } else { HAZE }, 0, 0);
                zones.push(RailZone { hit: RailHit::EditSpace(i), rect: edit, tip: "Edit name and icon".to_string() });
            }
            zones.push(RailZone { hit: RailHit::Space(i), rect, tip: format!("{}   Alt {}", space.name, i + 1) });
            y += row + gap;
        }
        let rect = item(y);
        back(scene, rect, false, hover == Some(RailHit::NewSpace));
        let bx = icon_x(chip_w, inset);
        scene.quads.push(Quad { rect: [bx, y + inset, chip_w, chip_w], fill: white(0.09), radius: (7.0 * k).round(), ..Default::default() });
        ico(scene, "plus", bx + chip_w / 2.0, y + row / 2.0, 12.0 * k, SOFT, 0, 0);
        text(scene, "New workspace", y, bx, chip_w, SOFT, false, 0, 0.0);
        zones.push(RailZone { hit: RailHit::NewSpace, rect, tip: "New workspace".to_string() });
        y += row;
    }
    y = rule(scene, y);

    let foot = bottom - (10.0 * k).round() - row * 5.0 - gap * 4.0;
    let floor = foot - (15.0 * k).round();
    let marks = store::marks();
    let dent = (7.0 * k).round();
    let list_top = y;
    let skip = RAIL.get().0;
    let mut idx = 0usize;
    let mut drawn = 0usize;
    for (i, mark) in marks.iter().enumerate() {
        let at = idx;
        idx += 1;
        let show = at >= skip && y + row <= floor;
        let rect = item(y);
        let hot = hover == Some(RailHit::Mark(i));
        let fx = icon_x(fav_w, dent);
        if mark.url.is_empty() {
            let open = wide && folds.contains(&mark.name);
            if show {
                back(scene, rect, false, hot);
                ico(scene, "folder", fx + fav_w / 2.0, y + row / 2.0, 14.0 * k, faded(tone_u8(warm()), 0.9), 0, 0);
                text(scene, &mark.name, y, fx, fav_w, if open { INK } else { SOFT }, false, 0, 0.0);
                zones.push(RailZone { hit: RailHit::Mark(i), rect, tip: mark.name.clone() });
                y += row + gap;
                drawn += 1;
            }
            if open {
                let start = y;
                let step = (22.0 * k).round();
                for (j, kid) in mark.kids.iter().enumerate().filter(|(_, m)| !m.url.is_empty()) {
                    let at = idx;
                    idx += 1;
                    if at < skip || y + row > floor {
                        continue;
                    }
                    let mut rect = item(y);
                    rect[2] -= step;
                    if !flip {
                        rect[0] += step;
                    }
                    back(scene, rect, false, hover == Some(RailHit::Kid(i, j)));
                    let kx = if flip { rect[0] + rect[2] - dent - fav_w } else { rect[0] + dent };
                    let host = store::host(&kid.url);
                    let key = store::host_key(&host);
                    load(key);
                    site(scene, key, &host, kx + fav_w / 2.0, y + row / 2.0, 16.0 * k, 0);
                    let space = (11.0 * k).round();
                    let (lx, lw, side) = if flip { (kx - space, kx - space - rect[0] - 6.0 * k, 4) } else { (kx + fav_w + space, rect[0] + rect[2] - 6.0 * k - (kx + fav_w + space), 0) };
                    scene.labels.push(Label { text: store::label(kid), x: lx, y: y + row / 2.0, size: 13.5 * k, color: SOFT, width: lw.max(1.0), side, ..Default::default() });
                    zones.push(RailZone { hit: RailHit::Kid(i, j), rect, tip: kid.url.clone() });
                    y += row + gap;
                    drawn += 1;
                }
                if y > start {
                    let lx = if flip { x0 + width - pad - (15.0 * k).round() } else { x0 + pad + (15.0 * k).round() };
                    scene.quads.push(Quad { rect: [lx, start, 1.0, (y - start - gap).max(0.0)], fill: white(0.16), ..Default::default() });
                    y += gap;
                }
            }
        } else if show {
            back(scene, rect, false, hot);
            let host = store::host(&mark.url);
            let key = store::host_key(&host);
            load(key);
            site(scene, key, &host, fx + fav_w / 2.0, y + row / 2.0, 16.0 * k, 0);
            text(scene, &mark.name, y, fx, fav_w, SOFT, false, 0, 0.0);
            zones.push(RailZone { hit: RailHit::Mark(i), rect, tip: if wide && !mark.name.is_empty() { mark.url.clone() } else { store::label(mark) } });
            y += row + gap;
            drawn += 1;
        }
    }
    let room = ((floor - list_top) / (row + gap)).floor().max(1.0) as usize;
    let max = idx.saturating_sub(room.min(idx));
    RAIL.set((if drawn == 0 { 0 } else { skip.min(max) }, max));

    rule(scene, floor);
    let mut y = foot;
    let gx = icon_x(fav_w, dent);
    let keep = kept();
    let tools: [(RailHit, &str, String, String); 5] = [
        (RailHit::Exts, "puzzle", "Extensions".to_string(), hint("Extensions", "exts")),
        (RailHit::Down, "download", "Downloads".to_string(), hint("Downloads", "downloads")),
        (RailHit::Mem, "", format!("{:.2} GB", view.memory as f32 / 1024.0), format!("Memory {:.2} GB, processor {:.0}%. Click for limits", view.memory as f32 / 1024.0, view.cpu)),
        (RailHit::Gear, "settings", "Settings".to_string(), hint("Settings", "settings")),
        (RailHit::Keep, if right { "panel-right" } else { "panel-left" }, if keep { "Fold away".to_string() } else { "Keep open".to_string() }, if keep { "Fold the rail away".to_string() } else { "Keep the rail open".to_string() }),
    ];
    for (hit, icon, label, tip) in tools {
        let rect = item(y);
        let hot = hover == Some(hit);
        back(scene, rect, false, hot);
        if icon.is_empty() {
            ico(scene, "gauge", gx + fav_w / 2.0, y + row / 2.0, 16.0 * k, if capped() { tone_u8(warm()) } else { SOFT }, 0, 0);
            text(scene, &label, y, gx, fav_w, SOFT, false, 2, 0.0);
        } else {
            let color = if hit == RailHit::Keep && keep { tone_u8(warm()) } else if hot { INK } else { SOFT };
            ico(scene, icon, gx + fav_w / 2.0, y + row / 2.0, 16.0 * k, color, 0, 0);
            text(scene, &label, y, gx, fav_w, SOFT, false, 0, 0.0);
        }
        zones.push(RailZone { hit, rect, tip });
        y += row + gap;
    }
}

fn capped() -> bool {
    store::limit() > 0 || crate::limit::flag("cpu_on")
}

fn bar_tools(b: &mut Build, view: &View, cy: f32, edge: f32, room: f32) -> f32 {
    let k = b.k;
    let round = (9.0 * k).round();
    let mut list: Vec<(RailHit, String, f32, String)> = vec![
        (RailHit::Gear, "settings".to_string(), 30.0, hint("Settings", "settings")),
        (RailHit::Mem, String::new(), 96.0, format!("Memory {:.2} GB, processor {:.0}%. Click for limits", view.memory as f32 / 1024.0, view.cpu)),
        (RailHit::Down, "download".to_string(), 30.0, hint("Downloads", "downloads")),
        (RailHit::Exts, "puzzle".to_string(), 30.0, hint("Extensions", "exts")),
    ];
    for (n, ext) in crate::exts::pinned().into_iter().rev() {
        list.push((RailHit::Ext(n), format!("ext:{}", ext.id), 30.0, ext.name));
    }
    let mut used = 0.0;
    let mut shown = Vec::new();
    for item in list {
        let tw = (item.2 * k).round();
        if used + tw > room && !shown.is_empty() {
            continue;
        }
        used += tw;
        shown.push((item, tw));
    }
    let mut x = edge - used;
    let start = x;
    for ((hit, icon, _, tip), tw) in shown.into_iter().rev() {
        let rect = [x, cy - (16.0 * k).round(), tw, (32.0 * k).round()];
        let hot = b.hover == Hit::Rail(hit);
        if hot {
            b.scene.quads.push(Quad { rect, fill: white(0.1), radius: round, ..Default::default() });
        }
        if let Some(id) = icon.strip_prefix("ext:") {
            let side = (20.0 * k).round();
            let key = crate::exts::icon_key(id);
            site(&mut b.scene, key, &tip, rect[0] + tw / 2.0, cy, side, 0);
        } else if icon.is_empty() {
            let bx = rect[0] + (9.0 * k).round();
            ico(&mut b.scene, "gauge", bx + 8.0 * k, cy, 16.0 * k, if capped() { tone_u8(warm()) } else if hot { INK } else { SOFT }, 0, 0);
            b.scene.labels.push(Label { text: format!("{:.2} GB", view.memory as f32 / 1024.0), x: bx + 24.0 * k, y: cy, size: 11.5 * k, color: SOFT, width: 60.0 * k, face: 2, ..Default::default() });
        } else {
            ico(&mut b.scene, &icon, rect[0] + tw / 2.0, cy, 16.0 * k, if hot { INK } else { SOFT }, 0, 0);
        }
        b.zone(Hit::Rail(hit), rect, &tip);
        x += tw;
    }
    let _ = start;
    used
}

fn rail_row(b: &mut Build, view: &View, y0: f32) {
    let k = b.k;
    let w = view.width;
    let row = (32.0 * k).round();
    let cy = y0 + row / 2.0;
    let chip_w = (22.0 * k).round();
    let fav_w = (18.0 * k).round();
    let round = (9.0 * k).round();
    let hot = |b: &Build, hit: RailHit| b.hover == Hit::Rail(hit);
    let right = w - (10.0 * k).round();
    let inset = (5.0 * k).round();
    let mut x = (12.0 * k).round();
    if view.private {
        let name = "Private";
        let tw = inset + chip_w + (7.0 * k).round() + est(name, 13.5 * k).ceil() + (12.0 * k).round();
        let rect = [x, y0, tw, row];
        b.scene.quads.push(Quad { rect, fill: white(0.13), radius: round, ..Default::default() });
        chip(&mut b.scene, 80.0, "moon-star", [x + inset, y0 + inset, chip_w, chip_w], true, k);
        b.scene.labels.push(Label { text: name.to_string(), x: x + inset + chip_w + (7.0 * k).round(), y: cy, size: 13.5 * k, color: INK, width: tw - inset - chip_w - (7.0 * k).round(), bold: true, ..Default::default() });
        b.zone(Hit::Rail(RailHit::Space(0)), rect, "Nothing here is kept after you close the window");
        x += tw + (2.0 * k).round();
    } else {
        for (i, space) in view.spaces.iter().enumerate() {
            let on = i == view.space;
            let tw = inset + chip_w + (7.0 * k).round() + est(&space.name, 13.5 * k).ceil() + (if on { 14.0 } else { 9.0 } * k).round();
            let rect = [x, y0, tw, row];
            if on {
                b.scene.quads.push(Quad { rect, fill: white(0.13), radius: round, ..Default::default() });
            } else if hot(b, RailHit::Space(i)) {
                b.scene.quads.push(Quad { rect, fill: white(0.08), radius: round, ..Default::default() });
            }
            chip(&mut b.scene, space.tilt, &space.icon, [x + inset, y0 + inset, chip_w, chip_w], on, k);
            b.scene.labels.push(Label { text: space.name.clone(), x: x + inset + chip_w + (7.0 * k).round(), y: cy, size: 13.5 * k, color: if on { INK } else { SOFT }, width: tw - inset - chip_w - (7.0 * k).round(), bold: on, ..Default::default() });
            b.zone(Hit::Rail(RailHit::Space(i)), rect, &format!("{}   Alt {}", space.name, i + 1));
            x += tw + (2.0 * k).round();
        }
        let rect = [x, y0, row, row];
        if hot(b, RailHit::NewSpace) {
            b.scene.quads.push(Quad { rect, fill: white(0.08), radius: round, ..Default::default() });
        }
        b.scene.quads.push(Quad { rect: [x + inset, y0 + inset, chip_w, chip_w], fill: white(0.09), radius: (7.0 * k).round(), ..Default::default() });
        ico(&mut b.scene, "plus", x + row / 2.0, cy, 12.0 * k, SOFT, 0, 0);
        b.zone(Hit::Rail(RailHit::NewSpace), rect, "New workspace");
        x += row;
    }
    x += (8.0 * k).round();
    b.scene.quads.push(Quad { rect: [x, cy - (8.0 * k).round(), 1.0, (16.0 * k).round()], fill: white(0.13), ..Default::default() });
    x += (9.0 * k).round();

    let marks = store::marks();
    let more = (30.0 * k).round();
    for (i, mark) in marks.iter().enumerate() {
        let name = mark.name.clone();
        let tw = (6.0 * k).round() + fav_w + if name.is_empty() { 0.0 } else { (7.0 * k).round() + est(&name, 13.5 * k).ceil() } + (8.0 * k).round();
        let last = i + 1 == marks.len();
        if x + tw > right - if last { 0.0 } else { more } {
            let rect = [right - more, y0, more, row];
            if hot(b, RailHit::More(i)) {
                b.scene.quads.push(Quad { rect, fill: white(0.1), radius: round, ..Default::default() });
            }
            ico(&mut b.scene, "chevrons-right", rect[0] + more / 2.0, cy, 16.0 * k, SOFT, 0, 0);
            b.zone(Hit::Rail(RailHit::More(i)), rect, "More bookmarks");
            break;
        }
        let rect = [x, y0, tw, row];
        if hot(b, RailHit::Mark(i)) {
            b.scene.quads.push(Quad { rect, fill: white(0.08), radius: round, ..Default::default() });
        }
        let fx = x + (6.0 * k).round();
        if mark.url.is_empty() {
            ico(&mut b.scene, "folder", fx + fav_w / 2.0, cy, 14.0 * k, faded(tone_u8(warm()), 0.9), 0, 0);
        } else {
            let host = store::host(&mark.url);
            let key = store::host_key(&host);
            load(key);
            site(&mut b.scene, key, &host, fx + fav_w / 2.0, cy, 16.0 * k, 0);
        }
        if !name.is_empty() {
        b.scene.labels.push(Label { text: name, x: fx + fav_w + (7.0 * k).round(), y: cy, size: 13.5 * k, color: SOFT, width: tw - (6.0 * k).round() - fav_w - (7.0 * k).round(), ..Default::default() });
        }
        b.zone(Hit::Rail(RailHit::Mark(i)), rect, &mark.url);
        x += tw + (2.0 * k).round();
    }
}

fn tiles() -> Vec<store::Mark> {
    store::tiles()
}

fn home(b: &mut Build, view: &View, card: [f32; 4]) {
    let k = b.k;
    let hover = b.hover;
    let mid = (card[0] + card[2] / 2.0).round();
    let narrow = card[2] < 840.0 * k;
    let per = if card[2] < 460.0 * k { 3 } else if narrow { 4 } else { 8 };
    let list = tiles();
    let lines = list.len().div_ceil(per) as f32;
    let counted = store::setting("home_stats").and_then(|v| v.as_bool()).unwrap_or(true);
    let big = if card[2] < 460.0 * k { 64.0 * k } else if narrow { 92.0 * k } else { (card[2] * 0.12).clamp(72.0 * k, 148.0 * k) }.round();
    let block_h = big + 34.0 * k + 56.0 * k + 36.0 * k + lines * 98.0 * k + 30.0 * k + 36.0 * k;
    let mut y = (card[1] + (card[3] - block_h) / 2.0 - 10.0 * k).max(card[1] + 20.0 * k).round();
    b.scene.labels.push(Label { text: "nisli".to_string(), x: mid, y: y + big * 0.5, size: big, color: INK, width: card[2], face: 1, side: 3, ..Default::default() });
    y += big + (34.0 * k).round();
    let sw = (580.0 * k).min(card[2] - 56.0 * k).round();
    let ask = [(mid - sw / 2.0).round(), y, sw, (56.0 * k).round()];
    b.scene.quads.push(Quad { rect: [ask[0] + 8.0 * k, y + 14.0 * k, sw - 16.0 * k, 50.0 * k], fill: [0.0, 0.0, 0.0, 0.5], radius: 18.0 * k, soft: 22.0 * k, ..Default::default() });
    b.scene.quads.push(Quad {
        rect: ask,
        fill: if hover == Hit::Ask { [0.07, 0.095, 0.135, 0.56] } else { [0.05, 0.07, 0.1, 0.46] },
        line: if hover == Hit::Ask { tone(warm(), 0.34) } else { white(0.1) },
        radius: (18.0 * k).round(),
        border: 1.0,
        ..Default::default()
    });
    ico(&mut b.scene, "search", ask[0] + (29.0 * k).round(), y + ask[3] / 2.0, 18.0 * k, tone_u8(warm()), 0, 0);
    b.scene.labels.push(Label { text: "Type a URL, a search or a command".to_string(), x: ask[0] + 51.0 * k, y: y + ask[3] / 2.0, size: 15.5 * k, color: SOFT, width: sw - 130.0 * k, ..Default::default() });
    b.scene.labels.push(Label { text: cmd::keys("bar"), x: ask[0] + sw - 66.0 * k, y: y + ask[3] / 2.0, size: 11.5 * k, color: FAINT, width: 60.0 * k, face: 2, ..Default::default() });
    b.zone(Hit::Ask, ask, "");
    y += ask[3] + (36.0 * k).round();
    let cell = (96.0 * k).round();
    for (i, mark) in list.iter().enumerate() {
        let (col, line) = (i % per, i / per);
        let count = per.min(list.len() - line * per);
        let start = (mid - count as f32 * cell / 2.0).round();
        let lift = if hover == Hit::Tile(i) { -(3.0 * k).round() } else { 0.0 };
        let rect = [start + col as f32 * cell, y + line as f32 * (98.0 * k).round(), cell, (90.0 * k).round()];
        let side = (56.0 * k).round();
        let disc = [rect[0] + ((cell - side) / 2.0).round(), rect[1] + lift, side, side];
        b.scene.quads.push(Quad { rect: [disc[0] + 6.0 * k, disc[1] + 12.0 * k, 44.0 * k, 44.0 * k], fill: [0.0, 0.0, 0.0, 0.5], radius: 18.0 * k, soft: 16.0 * k, ..Default::default() });
        b.scene.quads.push(Quad {
            rect: disc,
            fill: if hover == Hit::Tile(i) { [0.07, 0.095, 0.135, 0.6] } else { [0.05, 0.07, 0.1, 0.46] },
            line: if hover == Hit::Tile(i) { tone(warm(), 0.38) } else { white(0.1) },
            radius: (18.0 * k).round(),
            border: 1.0,
            ..Default::default()
        });
        let host = store::host(&mark.url);
        let key = store::host_key(&host);
        load(key);
        site(&mut b.scene, key, &host, disc[0] + side / 2.0, disc[1] + side / 2.0, 26.0 * k, 0);
        b.scene.labels.push(Label { text: mark.name.clone(), x: rect[0] + cell / 2.0, y: rect[1] + 74.0 * k + lift, size: 12.5 * k, color: if hover == Hit::Tile(i) { INK } else { SOFT }, width: cell - 10.0 * k, side: 3, ..Default::default() });
        b.zone(Hit::Tile(i), rect, &mark.url);
    }
    y += lines * (98.0 * k).round() + (22.0 * k).round();
    let given = {
        let text = view.freed.to_string();
        let mut out = String::new();
        for (i, c) in text.chars().enumerate() {
            if i > 0 && (text.len() - i) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        format!("{out} MB given back")
    };
    let stats = [("moon", format!("{} {} asleep", view.asleep, if view.asleep == 1 { "tab" } else { "tabs" })), ("", given), ("shield", format!("{} trackers stopped", block::count()))];
    let widths: Vec<f32> = stats.iter().map(|(icon, t)| if icon.is_empty() { 0.0 } else { (14.0 * k).round() + (7.0 * k).round() } + est(t, 12.5 * k).ceil()).collect();
    let space = (26.0 * k).round();
    let total = widths.iter().sum::<f32>() + space * (stats.len() as f32 - 1.0) + (32.0 * k).round();
    if counted && y + 36.0 * k < card[1] + card[3] - 8.0 * k && total < card[2] - 20.0 * k {
        let left = (mid - total / 2.0).round();
        let rect = [left, y, total, (36.0 * k).round()];
        b.scene.quads.push(Quad { rect, fill: [0.05, 0.07, 0.1, 0.34], line: white(0.07), radius: (12.0 * k).round(), border: 1.0, ..Default::default() });
        let mut x = left + (16.0 * k).round();
        for ((icon, text), width) in stats.iter().zip(&widths) {
            let mut tx = x;
            if !icon.is_empty() {
                ico(&mut b.scene, icon, x + (7.0 * k).round(), y + rect[3] / 2.0, 14.0 * k, tone_u8(warm()), 0, 0);
                tx += (21.0 * k).round();
            }
            b.scene.labels.push(Label { text: text.clone(), x: tx, y: y + rect[3] / 2.0, size: 12.5 * k, color: SOFT, width: *width + 8.0 * k, ..Default::default() });
            x += width + space;
        }
    }
}

pub fn refresh() {
    let Some(view) = shell::view() else {
        return;
    };
    let (hover, down, drag, folds) = st(|s| (s.hover, s.down, s.drag.as_ref().map(|d| (d.id, d.x, d.moved)), s.folds.clone()));
    let k = view.scale;
    let (w, h) = (view.width, view.height);
    let mut b = Build { scene: Scene::default(), zones: Vec::new(), k, hover, down };
    let ins = insets(k);
    let place = side();
    let keep = kept();
    let bar = rows(k);
    let top = ins[1] as f32;
    let split = view.panes.len() > 1;

    b.scene.quads.push(Quad { rect: [-60.0 * k, -60.0 * k, w + 120.0 * k, top + 56.0 * k], fill: [0.02, 0.03, 0.05, 0.6], soft: 10.0 * k, ..Default::default() });
    if place != Side::Row {
        let rw = rail_width(k, keep);
        let rx = if place == Side::Right { w - rw } else { 0.0 };
        b.scene.quads.push(Quad { rect: [rx, top, rw, h - top], fill: [0.02, 0.03, 0.05, 0.3], ..Default::default() });
        b.scene.quads.push(Quad { rect: [if place == Side::Right { rx } else { rw - 1.0 }, top + 8.0 * k, 1.0, h - top], fill: white(0.07), ..Default::default() });
    }
    let shade = b.scene.quads.clone();

    for pane in &view.panes {
        let rc = pane.rect;
        let tab = view.tabs.get(pane.tab);
        if split {
            let r = 0.0;
            b.scene.quads.push(Quad { rect: [rc[0] + 4.0 * k, rc[1] + 10.0 * k, rc[2] - 8.0 * k, rc[3] - 8.0 * k], fill: [0.0, 0.0, 0.0, 0.55], radius: r, soft: 18.0 * k, ..Default::default() });
            if tab.is_some_and(|t| t.home) {
                b.scene.quads.push(Quad { rect: rc, fill: white(0.03), radius: r, ..Default::default() });
            }
            if pane.lit {
                b.scene.quads.push(Quad { rect: [rc[0] - 5.0 * k, rc[1] - 5.0 * k, rc[2] + 10.0 * k, rc[3] + 10.0 * k], fill: tone(warm(), 0.16), radius: r, soft: 9.0 * k, ..Default::default() });
            }
            b.scene.quads.push(Quad {
                rect: [rc[0] - 1.5, rc[1] - 1.5, rc[2] + 3.0, rc[3] + 3.0],
                line: if pane.lit { tone(warm(), 0.72) } else { white(0.1) },
                radius: r,
                border: 1.5,
                ..Default::default()
            });
        }
        if tab.is_some_and(|t| t.home) {
            home(&mut b, &view, rc);
        }
    }
    if split {
        for (p, pane) in view.panes.iter().enumerate() {
            let Some(tab) = view.tabs.get(pane.tab) else {
                continue;
            };
            let rc = pane.rect;
            let by = rc[1] - (34.0 * k).round();
            let cy = by + (17.0 * k).round();
            let fade = if pane.lit { 1.0 } else { 0.8 };
            let btn = (26.0 * k).round();
            let mut right = rc[0] + rc[2] - (2.0 * k).round();
            for (hit, icon, tip) in [(Hit::PaneShut(p), "x", "Take this page out of split view"), (Hit::PaneSolo(p), "maximize-2", "Show only this page"), (Hit::PaneSwap(p), "arrow-left-right", "Swap sides")] {
                let rect = [right - btn, cy - btn / 2.0, btn, btn];
                if hover == hit {
                    b.scene.quads.push(Quad { rect, fill: if matches!(hit, Hit::PaneShut(_)) { [0.86, 0.22, 0.28, 0.24] } else { white(0.14) }, radius: (8.0 * k).round(), ..Default::default() });
                }
                ico(&mut b.scene, icon, rect[0] + btn / 2.0, cy, 14.0 * k, if hover == hit { INK } else { faded(INK, if pane.lit { 0.86 } else { 0.66 }) }, 0, 0);
                b.zone(hit, rect, tip);
                right -= btn + (2.0 * k).round();
            }
            let go = [rc[0] + (2.0 * k).round(), cy - btn / 2.0, right - rc[0] - (4.0 * k).round(), btn];
            if hover == Hit::PaneAddr(p) {
                b.scene.quads.push(Quad { rect: go, fill: white(0.08), radius: (8.0 * k).round(), ..Default::default() });
            }
            let fav = (16.0 * k).round();
            let (name, path) = if tab.home { ("New tab".to_string(), String::new()) } else { split_url(&tab.url, &tab.host) };
            let words = (est(&name, 12.5 * k) * 1.08 + est(&path, 12.5 * k)).min(go[2] - 36.0 * k);
            let fx = (go[0] + ((go[2] - fav - 8.0 * k - words) / 2.0).max(6.0 * k)).round();
            if tab.home {
                ico(&mut b.scene, "search", fx + fav / 2.0, cy, 14.0 * k, faded(HAZE, fade), 0, 0);
            } else {
                site(&mut b.scene, tab.icon, &tab.host, fx + fav / 2.0, cy, 16.0 * k, 0);
            }
            b.scene.labels.push(Label { text: name, rest: path, x: fx + fav + (8.0 * k).round(), y: cy, size: 12.5 * k, color: faded(if tab.home { FAINT } else { INK }, fade), width: (go[0] + go[2] - fx - fav - 12.0 * k).max(1.0), bold: !tab.home, ..Default::default() });
            b.zone(Hit::PaneAddr(p), go, &hint("Edit the address", "address"));
        }
        let (a, c) = (view.panes[0].rect, view.panes[1].rect);
        let gap = [a[0] + a[2], a[1], c[0] - a[0] - a[2], a[3]];
        let live = hover == Hit::Divider || down == Hit::Divider;
        let tall = (if live { 72.0 } else { 44.0 } * k).round();
        let wide = (4.0 * k).round();
        b.scene.quads.push(Quad {
            rect: [(gap[0] + (gap[2] - wide) / 2.0).round(), (gap[1] + (gap[3] - tall) / 2.0).round(), wide, tall],
            fill: if live { tone(warm(), 1.0) } else { white(0.34) },
            radius: wide / 2.0,
            ..Default::default()
        });
        b.zone(Hit::Divider, gap, "Drag to resize. Double-click for equal halves");
    }

    let c1 = (21.0 * k).round();
    let c2 = (65.0 * k).round();
    let logo = [(12.0 * k).round(), (3.0 * k).round(), (38.0 * k).round(), (36.0 * k).round()];
    if hover == Hit::Logo {
        b.scene.quads.push(Quad { rect: logo, fill: white(0.12), radius: (11.0 * k).round(), ..Default::default() });
    }
    let mark = (34.0 * k).round();
    b.scene.pictures.push(Picture { key: MARK, rect: [logo[0] + ((logo[2] - mark) / 2.0).round(), logo[1] + ((logo[3] - mark) / 2.0).round(), mark, mark], ..Default::default() });
    b.zone(Hit::Logo, logo, "Menu");

    let cap = (46.0 * k).round();
    let tall = (c1 * 2.0).round();
    let caps = w - cap * 3.0;
    for (i, (hit, icon, tip)) in [(Hit::Min, "minus", "Minimize"), (Hit::Max, "square", if view.maximized { "Restore" } else { "Maximize" }), (Hit::Shut, "x", "Close")].into_iter().enumerate() {
        let rect = [caps + cap * i as f32, 0.0, cap, tall];
        if hover == hit {
            let fill = if hit == Hit::Shut { [0.86, 0.17, 0.22, 1.0] } else { white(0.1) };
            b.scene.quads.push(Quad { rect, fill, ..Default::default() });
        }
        ico(&mut b.scene, icon, rect[0] + cap / 2.0, c1, 14.0 * k, if hover == hit { INK } else { DIM }, 0, 0);
        b.zone(hit, rect, tip);
    }
    let rule = caps - (6.0 * k).round();
    b.scene.quads.push(Quad { rect: [rule, c1 - (7.0 * k).round(), 1.0, (14.0 * k).round()], fill: white(0.14), ..Default::default() });

    let gap = (4.0 * k).round();
    let x0 = (58.0 * k).round();
    let x1 = rule - (10.0 * k).round();
    let pin_w = (34.0 * k).round();
    let new_w = (32.0 * k).round();
    let pins = view.tabs.iter().filter(|t| t.pinned).count() as f32;
    let loose = view.tabs.iter().filter(|t| !t.pinned).count() as f32;
    let room = (x1 - x0) - pins * (pin_w + gap) - (new_w + gap) - gap * (loose - 1.0).max(0.0);
    let (least, most, lit) = ((26.0 * k).round(), (200.0 * k).round(), (132.0 * k).round());
    let mut tab_w = if loose > 0.0 { (room / loose).floor().clamp(least, most) } else { most };
    let mut on_w = tab_w;
    if tab_w < lit && view.tabs.get(view.active).is_some_and(|t| !t.pinned) {
        on_w = lit;
        tab_w = if loose > 1.0 { ((room - lit) / (loose - 1.0)).floor().clamp(least, most) } else { lit };
    }
    let widths: Vec<f32> = view.tabs.iter().enumerate().map(|(i, t)| if t.pinned { pin_w } else if i == view.active { on_w } else { tab_w }).collect();
    let mut starts = Vec::with_capacity(widths.len());
    let mut run = 0.0;
    for width in &widths {
        starts.push(run);
        run += width + gap;
    }
    let limit = x1 - new_w - gap;
    let crowded = x0 + run - gap > limit + 0.5;
    let mut skip = 0.0;
    if crowded {
        let end = starts.get(view.active).map(|s| s + widths[view.active]).unwrap_or(0.0);
        skip = starts.iter().copied().find(|s| x0 + end - s <= limit).unwrap_or(0.0);
    }
    let mut x = x0 - skip;
    let mut slots = Vec::new();
    let mut lamp = [x0 + 18.0 * k, c1];
    let th = (32.0 * k).round();
    for (i, tab) in view.tabs.iter().enumerate() {
        let active = i == view.active;
        let hot = hover == Hit::Tab(i) || hover == Hit::Close(i);
        let tw = if tab.pinned { pin_w } else if active { on_w } else { tab_w };
        if crowded && (x < x0 - 0.5 || x + tw > limit + 0.5) {
            x += tw + gap;
            continue;
        }
        let slot = tab.id + 1000;
        let px = drag.filter(|d| d.0 == tab.id && d.2).map(|d| d.1).unwrap_or(x);
        b.scene.slots.push(Slot { id: slot, x: px, w: tw });
        slots.push((i, x, tw, tab.pinned));
        let rect = [px, c1 - th / 2.0, tw, th];
        let radius = (10.0 * k).round();
        if active {
            b.scene.quads.push(Quad { rect: [px + 4.0 * k, c1 - 6.0 * k, tw - 8.0 * k, 26.0 * k], fill: [0.0, 0.0, 0.0, 0.5], radius, soft: 12.0 * k, slot, side: 2, ..Default::default() });
            b.scene.quads.push(Quad { rect, fill: [0.9, 0.93, 0.98, 0.18], line: white(0.15), radius, border: 1.0, slot, side: 2, ..Default::default() });
        } else if tab.other {
            b.scene.quads.push(Quad { rect, fill: white(0.11), line: white(0.08), radius, border: 1.0, slot, side: 2, ..Default::default() });
        } else {
            let fill = if hot { 0.11 } else if tab.asleep { 0.028 } else { 0.055 };
            b.scene.quads.push(Quad { rect, fill: white(fill), line: white(0.035), radius, border: 1.0, slot, side: 2, ..Default::default() });
        }
        if tab.loading {
            b.scene.quads.push(Quad { rect: [px + 10.0 * k, c1 + 13.0 * k, tw - 20.0 * k, 2.0 * k], fill: tone(warm(), 1.0), radius: k, sweep: true, slot, side: 2, ..Default::default() });
        }
        let wide = !tab.pinned && tw > 58.0 * k;
        let fav = (18.0 * k).round();
        let icon_x = if wide { px + (9.0 * k).round() + fav / 2.0 } else { px + (tw / 2.0).round() };
        if active {
            lamp = [icon_x, c1];
        }
        if tab.home {
            ico(&mut b.scene, "search", icon_x, c1, 14.0 * k, if active { INK } else { HAZE }, slot, 0);
        } else if tab.url.starts_with("nisli://") {
            b.scene.pictures.push(Picture { key: MARK, rect: [(icon_x - fav / 2.0).round(), (c1 - fav / 2.0).round(), fav, fav], slot, ..Default::default() });
        } else {
            site(&mut b.scene, tab.icon, &tab.host, icon_x, c1, 16.0 * k, slot);
        }
        if wide {
            let box_w = (20.0 * k).round();
            let closable = active || (hot && tw > 92.0 * k);
            let mut right = px + tw - (6.0 * k).round();
            if closable {
                let cl = [right - box_w, c1 - box_w / 2.0, box_w, box_w];
                if hover == Hit::Close(i) {
                    b.scene.quads.push(Quad { rect: cl, fill: white(0.16), radius: (6.0 * k).round(), slot, side: 1, ..Default::default() });
                }
                ico(&mut b.scene, "x", cl[0] + box_w / 2.0, c1, 14.0 * k, if hover == Hit::Close(i) { INK } else { faded(INK, 0.66) }, slot, 1);
                b.zone(Hit::Close(i), cl, &hint("Close tab", "close"));
                right -= box_w;
            }
            if tab.asleep && !hot {
                ico(&mut b.scene, "moon", right - box_w / 2.0, c1, 12.0 * k, DOZE, slot, 1);
                right -= box_w;
            } else if tab.muted && !hot {
                ico(&mut b.scene, "volume-x", right - box_w / 2.0, c1, 14.0 * k, DOZE, slot, 1);
                right -= box_w;
            }
            if tab.pane > 0 && tw > 110.0 * k {
                ico(&mut b.scene, if tab.pane == 1 { "panel-left" } else { "panel-right" }, right - box_w / 2.0, c1, 14.0 * k, if active { tone_u8(warm()) } else { HAZE }, slot, 1);
                right -= box_w;
            }
            let text_x = px + (9.0 * k).round() + fav + (8.0 * k).round();
            b.scene.labels.push(Label {
                text: tab.title.clone(),
                x: text_x,
                y: c1,
                size: 13.5 * k,
                color: if active || tab.other || hot { INK } else if tab.asleep { DOZE } else { SOFT },
                width: (right - text_x - 2.0 * k).max(1.0),
                bold: active,
                slot,
                side: 2,
                ..Default::default()
            });
        }
        b.zone(Hit::Tab(i), [x, c1 - th / 2.0, tw, th], if tab.asleep { "Asleep, click to wake" } else { &tab.title });
        if view.mark == Some(i) {
            b.scene.quads.push(Quad { rect: [x - gap / 2.0 - 1.5 * k, c1 - 13.0 * k, 3.0 * k, 26.0 * k], fill: tone(warm(), 1.0), radius: 1.5 * k, ..Default::default() });
        }
        x += tw + gap;
    }
    let (shown, end) = slots.last().map_or((view.tabs.len(), x), |t| (t.0 + 1, t.1 + t.2 + gap));
    if view.mark.is_some_and(|m| m >= shown) {
        b.scene.quads.push(Quad { rect: [end - gap / 2.0 - 1.5 * k, c1 - 13.0 * k, 3.0 * k, 26.0 * k], fill: tone(warm(), 1.0), radius: 1.5 * k, ..Default::default() });
    }
    let x = if crowded { x.min(limit + gap).max(x0) } else { x };
    b.scene.slots.push(Slot { id: 999, x, w: new_w });
    let plus = [x, c1 - new_w / 2.0, new_w, new_w];
    if hover == Hit::New {
        b.scene.quads.push(Quad { rect: plus, fill: white(0.1), radius: (10.0 * k).round(), slot: 999, ..Default::default() });
    }
    ico(&mut b.scene, "plus", plus[0] + new_w / 2.0, c1, 14.0 * k, SOFT, 999, 0);
    b.zone(Hit::New, plus, &hint("New tab", "newtab"));

    let nb = (30.0 * k).round();
    let mut nx = (12.0 * k).round();
    let (tip_back, tip_forward, tip_reload) = (hint("Back", "back"), hint("Forward", "fwd"), hint("Reload", "reload"));
    for (hit, icon, on, tip) in [
        (Hit::Back, "arrow-left", view.back, tip_back.as_str()),
        (Hit::Forward, "arrow-right", view.forward, tip_forward.as_str()),
        (Hit::Reload, if view.loading { "x" } else { "rotate-cw" }, !view.home && !view.url.starts_with("nisli://"), if view.loading { "Stop" } else { tip_reload.as_str() }),
    ] {
        b.press(hit, [nx, c2 - nb / 2.0, nb, nb], icon, 16.0 * k, on, (9.0 * k).round(), tip);
        nx += nb;
    }
    let ox = nx + (6.0 * k).round();
    let tools_w = if place == Side::Row { bar_tools(&mut b, &view, c2, w - (10.0 * k).round(), (w - (10.0 * k).round() - ox - 260.0 * k).max(0.0)) } else { 0.0 };
    let omni = [ox, c2 - (16.0 * k).round(), w - (10.0 * k).round() - ox - if tools_w > 0.0 { tools_w + (8.0 * k).round() } else { 0.0 }, (32.0 * k).round()];
    let warmed = hover == Hit::Pill || hover == Hit::Star || hover == Hit::Lock || hover == Hit::Zoom;
    b.scene.quads.push(Quad {
        rect: omni,
        fill: if warmed { [0.035, 0.05, 0.075, 0.66] } else { [0.025, 0.035, 0.055, 0.52] },
        line: white(if warmed { 0.17 } else { 0.09 }),
        radius: (10.0 * k).round(),
        border: 1.0,
        ..Default::default()
    });
    let own = view.url.starts_with("nisli://");
    let sheet = own;
    let lead_x = omni[0] + (11.0 * k).round() + (7.0 * k).round();
    if own {
        let s = (18.0 * k).round();
        b.scene.pictures.push(Picture { key: MARK, rect: [(lead_x - s / 2.0).round(), (c2 - s / 2.0).round(), s, s], ..Default::default() });
    } else {
        if !view.home {
            let side = (24.0 * k).round();
            let rect = [(lead_x - side / 2.0).round(), (c2 - side / 2.0).round(), side, side];
            if hover == Hit::Lock {
                b.scene.quads.push(Quad { rect, fill: white(0.14), radius: (7.0 * k).round(), ..Default::default() });
            }
            b.zone(Hit::Lock, rect, "Site settings");
        }
        ico(&mut b.scene, if view.home { "search" } else if view.url.starts_with("https://") { "lock" } else { "globe" }, lead_x, c2, 14.0 * k, if hover == Hit::Lock { INK } else { HAZE }, 0, 0);
    }
    let star = (26.0 * k).round();
    let star_rect = [omni[0] + omni[2] - (3.0 * k).round() - star, c2 - star / 2.0, star, star];
    let can_mark = !view.home && !own;
    let shown_url = if sheet { crate::panel::page_meta().0.to_string() } else { view.url.clone() };
    if can_mark && hover == Hit::Star {
        b.scene.quads.push(Quad { rect: star_rect, fill: white(0.14), radius: (8.0 * k).round(), ..Default::default() });
    }
    ico(
        &mut b.scene,
        if view.marked { "star-fill" } else { "star" },
        star_rect[0] + star / 2.0,
        c2,
        14.0 * k,
        if view.marked { tone_u8(warm()) } else if !can_mark { faded(HAZE, 0.3) } else if hover == Hit::Star { INK } else { HAZE },
        0,
        0,
    );
    if can_mark {
        b.zone(Hit::Star, star_rect, if view.marked { "Remove this bookmark" } else { "Bookmark this page" });
    }
    let mut edge = star_rect[0];
    if view.zoom != 100 && can_mark {
        let label = format!("{}%", view.zoom);
        let zw = (est(&label, 11.0 * k) * 1.12 + 32.0 * k).round();
        let rect = [edge - (6.0 * k).round() - zw, c2 - (11.0 * k).round(), zw, (22.0 * k).round()];
        b.scene.quads.push(Quad { rect, fill: if hover == Hit::Zoom { tone(warm(), 0.3) } else { tone(warm(), 0.17) }, radius: (7.0 * k).round(), ..Default::default() });
        ico(&mut b.scene, "zoom-in", rect[0] + (13.0 * k).round(), c2, 13.0 * k, tone_u8(warm()), 0, 0);
        b.scene.labels.push(Label { text: label, x: rect[0] + (23.0 * k).round(), y: c2, size: 11.0 * k, color: INK, width: zw, face: 2, ..Default::default() });
        b.zone(Hit::Zoom, rect, "Page zoom. Click to change it");
        edge = rect[0];
    }
    let text_x = omni[0] + (34.0 * k).round();
    let (name, path) = if sheet { (shown_url, String::new()) } else { split_url(&shown_url, view.tabs.get(view.active).map(|t| t.host.as_str()).unwrap_or("")) };
    let blank = view.home && !sheet;
    b.scene.labels.push(Label {
        text: if blank { "Search or type a URL".to_string() } else { name },
        rest: if blank { String::new() } else { path },
        x: text_x,
        y: c2,
        size: 13.5 * k,
        color: if blank { FAINT } else { INK },
        width: (edge - text_x - 8.0 * k).max(1.0),
        bold: !blank,
        ..Default::default()
    });
    b.zone(Hit::Pill, [omni[0], omni[1], star_rect[0] - omni[0], omni[3]], &hint("Edit the address", "address"));

    match place {
        Side::Row => rail_row(&mut b, &view, bar),
        _ => {
            let right = place == Side::Right;
            let rw = rail_width(k, keep);
            let rx = if right { w - rw } else { 0.0 };
            let hot = match hover {
                Hit::Rail(hit) => Some(hit),
                _ => None,
            };
            let mut zones = Vec::new();
            rail_scene(&view, rx, top, h, keep, right, hot, &folds, &mut b.scene, &mut zones);
            for z in zones {
                b.zones.push(Zone { hit: Hit::Rail(z.hit), rect: z.rect, tip: z.tip });
            }
            if !keep {
                b.zone(Hit::RailArea, [rx, top, rw, h - top], "");
            } else {
                let ex = if right { rx } else { rx + rw - 6.0 * k };
                let live = hover == Hit::RailEdge || st(|s| s.edge);
                if live {
                    b.scene.quads.push(Quad { rect: [if right { rx } else { rx + rw - 2.0 * k }, top, 2.0 * k, h - top], fill: tone(warm(), 0.55), ..Default::default() });
                }
                b.zones.insert(0, Zone { hit: Hit::RailEdge, rect: [ex, top, 6.0 * k, h - top], tip: "Drag to resize".to_string() });
            }
        }
    }

    let (fw, fh) = (w.max(1.0) as u32, h.max(1.0) as u32);
    let ti = top as u32;
    let (li, ri) = (ins[0].max(0) as u32, ins[2].max(0) as u32);
    let bands = if view.home || split || view.url.starts_with("nisli://") {
        vec![[0, 0, fw, fh]]
    } else {
        vec![[0, 0, fw, ti + 1], [0, ti, li, fh.saturating_sub(ti)], [fw.saturating_sub(ri), ti, ri, fh.saturating_sub(ti)]]
    };
    let anchor = [(w - 660.0 * k).max(24.0 * k) / 2.0 + 6.0 * k, h * 0.17, (660.0 * k).min(w - 24.0 * k) - 12.0 * k];
    st(|s| {
        s.zones = b.zones;
        s.grip = if view.maximized { 0.0 } else { 5.0 * k };
        s.slots = slots;
        s.scale = k;
        s.lead = x0;
    });
    let stage = [ins[0] as f32, top, w - ins[0] as f32 - ins[2] as f32, h - top];
    let cards: Vec<[f32; 5]> = shell::cards().iter().map(|(rc, r, _)| [rc[0] as f32, rc[1] as f32, rc[2] as f32, rc[3] as f32, *r as f32]).collect();
    let shape = (view.home, w as u32, h as u32, cards.len());
    let reshaped = st(|s| std::mem::replace(&mut s.shape, shape) != shape);
    let scene = b.scene;
    let mut rest = Scene::default();
    let mut rest_rect = [0; 4];
    if let (Some(x), true) = (st(|s| s.guide), split) {
        let (a, c) = (view.panes[0].rect, view.panes[1].rect);
        let (from, span) = (a[0].min(c[0]), (a[0] + a[2]).max(c[0] + c[2]) - a[0].min(c[0]));
        let gx = (stage[0] + ((x - stage[0]) / stage[2].max(1.0)).clamp(0.22, 0.78) * stage[2]).clamp(from, from + span).round();
        let wide = (3.0 * k).round();
        rest.quads.push(Quad { rect: [gx - 7.0 * k, a[1], 14.0 * k, a[3]], fill: tone(warm(), 0.22), soft: 6.0 * k, ..Default::default() });
        rest.quads.push(Quad { rect: [gx - wide / 2.0, a[1], wide, a[3]], fill: tone(warm(), 1.0), radius: wide / 2.0, ..Default::default() });
        rest_rect = [(gx - 10.0 * k) as i32, a[1] as i32, (20.0 * k) as i32, a[3] as i32];
    }
    paint::edit(|p| {
        p.cards = cards;
        p.shade = shade;
        p.rest = rest;
        p.rest_rect = rest_rect;
        p.menu_dirty = true;
        p.stage = stage;
        p.shore_right = place == Side::Right;
        p.strip = scene;
        p.strip_size = (w.max(1.0) as u32, h.max(1.0) as u32);
        p.strip_dirty = true;
        p.anchor = anchor;
        p.bands = bands;
        p.lamp = lamp;
    });
    if reshaped {
        overlay::mask();
    }
}

pub fn anchor(which: Spot) -> ([f32; 2], bool) {
    st(|s| {
        let k = s.scale.max(0.5);
        let find = |hit: Hit| s.zones.iter().find(|z| z.hit == hit).map(|z| z.rect);
        let hit = match which {
            Spot::More => return (find(Hit::Logo).map(|r| [r[0], r[1] + r[3] + 6.0 * k]).unwrap_or([12.0 * k, 46.0 * k]), false),
            Spot::Mark(i) => Hit::Rail(RailHit::Mark(i)),
            Spot::Exts => Hit::Rail(RailHit::Exts),
        };
        let rect = find(hit).unwrap_or([300.0 * k, 90.0 * k, 0.0, 0.0]);
        match side() {
            Side::Right => ([rect[0] - 10.0 * k, rect[1] - 4.0 * k], true),
            Side::Left => ([rect[0] + rect[2] + 10.0 * k, rect[1] - 4.0 * k], false),
            Side::Row => ([rect[0], rect[1] + rect[3] + 6.0 * k], false),
        }
    })
}

pub fn spot(which: Spot) -> [f32; 2] {
    anchor(which).0
}

pub fn zoom_menu() {
    if let Some(rect) = st(|s| s.zones.iter().find(|z| z.hit == Hit::Zoom).map(|z| z.rect)) {
        overlay::menu_at([rect[0] + rect[2], rect[1] + rect[3] + 8.0], true, 220.0, cmd::zoom_items());
    }
}

pub fn rail_act(hit: RailHit) {
    match hit {
        RailHit::Space(i) => shell::switch_space(i),
        RailHit::EditSpace(i) => cmd::run(Cmd::EditSpace(i)),
        RailHit::NewSpace => cmd::run(Cmd::AskSpace),
        RailHit::Mark(i) => match store::marks().get(i) {
            Some(mark) if mark.url.is_empty() => {
                if side() == Side::Row {
                    cmd::run(Cmd::Folder(i));
                } else {
                    fold(i);
                    refresh();
                }
            }
            Some(mark) => shell::navigate(&mark.url),
            None => {}
        },
        RailHit::Kid(i, j) => {
            if let Some(kid) = store::marks().get(i).and_then(|m| m.kids.get(j).cloned()) {
                shell::navigate(&kid.url);
            }
        }
        RailHit::More(from) => cmd::run(Cmd::MoreMarks(from)),
        RailHit::Exts => cmd::run(Cmd::Extensions),
        RailHit::Down => cmd::run(Cmd::Downloads),
        RailHit::Ext(n) => crate::exts::run_at(n),
        RailHit::Mem => cmd::run(Cmd::Limits),
        RailHit::Gear => cmd::run(Cmd::Settings),
        RailHit::Keep => cmd::run(Cmd::PinMarks),
    }
}

fn zone(x: f32, y: f32) -> Hit {
    st(|s| {
        if y < s.grip {
            return Hit::None;
        }
        s.zones
            .iter()
            .find(|z| x >= z.rect[0] && x < z.rect[0] + z.rect[2] && y >= z.rect[1] && y < z.rect[1] + z.rect[3])
            .map(|z| z.hit)
            .unwrap_or(Hit::None)
    })
}

fn point(lparam: LPARAM) -> (f32, f32) {
    ((lparam & 0xFFFF) as i16 as f32, ((lparam >> 16) & 0xFFFF) as i16 as f32)
}

fn hit(lparam: LPARAM) -> Hit {
    let (x, y) = point(lparam);
    zone(x, y)
}

fn act(hit: Hit) {
    match hit {
        Hit::Logo => overlay::menu_at(spot(Spot::More), false, 260.0, cmd::main_items()),
        Hit::Back => shell::travel(-1),
        Hit::Forward => shell::travel(1),
        Hit::Reload => shell::reload(None),
        Hit::Close(i) => shell::close(i),
        Hit::New => shell::new_tab(),
        Hit::Pill | Hit::Ask => overlay::open_address(),
        Hit::Star => shell::bookmark(),
        Hit::Zoom => zoom_menu(),
        Hit::Lock => {
            if let Some(rect) = st(|s| s.zones.iter().find(|z| z.hit == Hit::Lock).map(|z| z.rect)) {
                overlay::menu_at([rect[0] - 4.0, rect[1] + rect[3] + 8.0], false, 270.0, cmd::site_items());
            }
        }
        Hit::Min => shell::frame(0),
        Hit::Max => shell::frame(1),
        Hit::Shut => shell::frame(2),
        Hit::Tile(i) => {
            if let Some(mark) = tiles().get(i) {
                shell::navigate(&mark.url);
            }
        }
        Hit::Rail(hit) => rail_act(hit),
        Hit::PaneAddr(p) => shell::pane_act(p, 0),
        Hit::PaneSwap(p) => shell::pane_act(p, 1),
        Hit::PaneSolo(p) => shell::pane_act(p, 2),
        Hit::PaneShut(p) => shell::pane_act(p, 3),
        Hit::Tab(_) | Hit::Divider | Hit::RailEdge | Hit::RailArea | Hit::None => {}
    }
}

fn set(hwnd: HWND, hover: Option<Hit>, down: Option<Hit>) {
    let (changed, moved) = st(|s| {
        let before = (s.hover, s.down);
        if let Some(h) = hover {
            s.hover = h;
        }
        if let Some(d) = down {
            s.down = d;
        }
        (before != (s.hover, s.down), before.0 != s.hover)
    });
    if moved && side() != Side::Row && !kept() && st(|s| matches!(s.hover, Hit::Rail(_) | Hit::RailArea) && s.down == Hit::None && s.drag.is_none()) {
        unsafe { SetTimer(hwnd, 3, 110, None) };
    }
    if moved {
        tip::hide();
        unsafe {
            KillTimer(hwnd, 1);
            SetTimer(hwnd, 1, 480, None);
        }
    }
    if changed {
        refresh();
    }
}

fn tooltip(hwnd: HWND) {
    let found = st(|s| {
        if s.drag.is_some() || s.down != Hit::None {
            return None;
        }
        s.zones.iter().find(|z| z.hit == s.hover && !z.tip.is_empty()).map(|z| (z.tip.clone(), z.rect, s.scale, z.hit))
    });
    if let Some((text, rect, k, hit)) = found {
        let mut at = match (hit, side()) {
            (Hit::Rail(_), Side::Right) => POINT { x: (rect[0] - 12.0 * k) as i32, y: (rect[1] + 4.0 * k) as i32 },
            (Hit::Rail(_), Side::Left) => POINT { x: (rect[0] + rect[2] + 10.0 * k) as i32, y: (rect[1] + 4.0 * k) as i32 },
            _ => POINT { x: rect[0] as i32, y: (rect[1] + rect[3] + 8.0 * k) as i32 },
        };
        unsafe { ClientToScreen(hwnd, &mut at) };
        match (hit, side()) {
            (Hit::Rail(_), Side::Right) => tip::show_left(&text, at.x, at.y),
            _ => tip::show(&text, at.x, at.y),
        }
    }
}

fn dragging(hwnd: HWND, x: f32, y: f32) {
    let pulled = st(|s| {
        let k = s.scale;
        let drag = s.drag.as_mut()?;
        if (x - drag.from.0).abs() > 5.0 || (y - drag.from.1).abs() > 5.0 {
            drag.moved = true;
        }
        let out = y < -24.0 * k || y > 64.0 * k;
        (drag.moved && out).then(|| (drag.id, drag.grab))
    });
    if let Some((id, grab)) = pulled {
        st(|s| {
            s.drag = None;
            s.down = Hit::None;
            s.hover = Hit::None;
        });
        let mut at = POINT { x: x as i32, y: y as i32 };
        unsafe { ClientToScreen(hwnd, &mut at) };
        match shell::index_of(id) {
            Some(index) => shell::tear(index, grab, at),
            None => {
                unsafe { ReleaseCapture() };
                refresh();
            }
        }
        return;
    }
    let step = st(|s| {
        let slots = s.slots.clone();
        let drag = s.drag.as_mut()?;
        if !drag.moved {
            return None;
        }
        drag.x = x - drag.grab;
        let from = shell::index_of(drag.id)?;
        let pinned = slots.iter().find(|t| t.0 == from)?.3;
        let centre = drag.x + slots.iter().find(|t| t.0 == from)?.2 / 2.0;
        let to = slots
            .iter()
            .filter(|t| t.3 == pinned)
            .min_by(|a, b| (a.1 + a.2 / 2.0 - centre).abs().total_cmp(&(b.1 + b.2 / 2.0 - centre).abs()))
            .map(|t| t.0)?;
        if from != to {
            s.hover = Hit::Tab(to);
        }
        Some((from, to))
    });
    match step {
        Some((from, to)) if from != to => shell::shift(from, to),
        Some(_) => refresh(),
        None => {}
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let _scope = shell::enter(unsafe { GetParent(hwnd) });
    match msg {
        WM_NCHITTEST => {
            let mut at = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut at) };
            let held = st(|s| s.drag.is_some());
            if held || zone(at.x as f32, at.y as f32) != Hit::None { HTCLIENT as LRESULT } else { HTTRANSPARENT as LRESULT }
        }
        WM_MOUSEMOVE if st(|s| s.edge) => {
            let x = point(lparam).0;
            let mut rc = unsafe { std::mem::zeroed() };
            unsafe { GetClientRect(hwnd, &mut rc) };
            let k = shell::view().map(|v| v.scale).unwrap_or(1.0);
            let width = if side() == Side::Right { rc.right as f32 - x } else { x };
            store::set_setting("rail_w", serde_json::json!((width / k).clamp(180.0, 420.0).round()));
            shell::relayout();
            0
        }
        WM_LBUTTONUP if st(|s| std::mem::replace(&mut s.edge, false)) => {
            unsafe { ReleaseCapture() };
            set(hwnd, Some(Hit::None), Some(Hit::None));
            refresh();
            0
        }
        WM_SETCURSOR if st(|s| s.edge || s.hover == Hit::RailEdge) => {
            unsafe { SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_SIZEWE)) };
            1
        }
        WM_MOUSEMOVE if st(|s| s.sizing) => {
            let x = point(lparam).0;
            st(|s| s.guide = Some(x));
            refresh();
            overlay::mask();
            0
        }
        WM_LBUTTONUP if st(|s| std::mem::replace(&mut s.sizing, false)) => {
            unsafe { ReleaseCapture() };
            let guide = st(|s| s.guide.take());
            set(hwnd, Some(Hit::None), Some(Hit::None));
            match guide {
                Some(x) => shell::set_ratio(x),
                None => overlay::mask(),
            }
            0
        }
        WM_MOUSEMOVE => {
            let fresh = st(|s| !std::mem::replace(&mut s.tracking, true));
            if fresh {
                let mut track = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
                unsafe { TrackMouseEvent(&mut track) };
            }
            if st(|s| s.drag.is_some()) {
                let (x, y) = point(lparam);
                dragging(hwnd, x, y);
            } else {
                set(hwnd, Some(hit(lparam)), None);
            }
            0
        }
        WM_MOUSELEAVE => {
            st(|s| s.tracking = false);
            if st(|s| s.drag.is_none()) {
                set(hwnd, Some(Hit::None), Some(Hit::None));
            }
            0
        }
        WM_CAPTURECHANGED if lparam as HWND != hwnd => {
            let stuck = st(|s| {
                let was = s.drag.take().is_some() | std::mem::replace(&mut s.sizing, false) | std::mem::replace(&mut s.edge, false);
                if was {
                    s.guide = None;
                    s.down = Hit::None;
                }
                was
            });
            if stuck {
                refresh();
                overlay::mask();
            }
            0
        }
        WM_TIMER if wparam == 3 => {
            unsafe { KillTimer(hwnd, 3) };
            if st(|s| matches!(s.hover, Hit::Rail(_) | Hit::RailArea) && s.down == Hit::None && s.drag.is_none()) {
                overlay::shore_open();
            }
            0
        }
        WM_TIMER => {
            unsafe { KillTimer(hwnd, 1) };
            tooltip(hwnd);
            0
        }
        WM_LBUTTONDBLCLK => {
            tip::hide();
            match hit(lparam) {
                Hit::Divider => shell::even_split(),
                Hit::Rail(RailHit::Space(i)) => cmd::run(Cmd::EditSpace(i)),
                other => set(hwnd, None, Some(other)),
            }
            0
        }
        WM_LBUTTONDOWN => {
            tip::hide();
            let now = hit(lparam);
            if now == Hit::Divider {
                st(|s| s.sizing = true);
                unsafe { SetCapture(hwnd) };
            }
            if now == Hit::RailEdge {
                st(|s| s.edge = true);
                unsafe { SetCapture(hwnd) };
            }
            if let Hit::Tab(i) = now {
                let (x, y) = point(lparam);
                st(|s| {
                    let left = s.slots.iter().find(|t| t.0 == i).map(|t| t.1).unwrap_or(x);
                    if let Some(id) = shell::id_of(i) {
                        s.drag = Some(Drag { id, grab: x - left, from: (x, y), x: left, moved: false });
                    }
                });
                if st(|s| s.drag.is_some()) {
                    unsafe { SetCapture(hwnd) };
                }
                shell::activate(i);
            }
            set(hwnd, None, Some(now));
            0
        }
        WM_LBUTTONUP => {
            let now = hit(lparam);
            let (down, held) = st(|s| (s.down, s.drag.take().is_some()));
            if held {
                unsafe { ReleaseCapture() };
            }
            set(hwnd, Some(now), Some(Hit::None));
            if held {
                refresh();
            } else if now == down {
                act(now);
            }
            0
        }
        WM_RBUTTONUP => {
            tip::hide();
            let (x, y) = point(lparam);
            match hit(lparam) {
                Hit::Tab(i) | Hit::Close(i) => overlay::menu_at([x, y + 8.0], false, 250.0, cmd::tab_items(i)),
                Hit::Rail(RailHit::Space(i)) | Hit::Rail(RailHit::EditSpace(i)) => overlay::menu_at([x, y + 8.0], side() == Side::Right, 270.0, cmd::space_items(i)),
                Hit::Rail(RailHit::Mark(i)) => overlay::menu_at([x, y + 8.0], side() == Side::Right, 220.0, cmd::mark_items(i)),
                Hit::Tile(i) => overlay::menu_at([x, y + 8.0], false, 230.0, cmd::tile_items(i)),
                _ => {}
            }
            0
        }
        WM_MBUTTONUP => {
            match hit(lparam) {
                Hit::Tab(i) | Hit::Close(i) => shell::close(i),
                Hit::Rail(RailHit::Mark(i)) => {
                    if let Some(mark) = store::marks().get(i).filter(|m| !m.url.is_empty()) {
                        shell::open(&mark.url);
                    }
                }
                _ => {}
            }
            0
        }
        WM_MOUSEWHEEL => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
            let on_rail = {
                let mut at = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
                let mut rc = unsafe { std::mem::zeroed() };
                unsafe {
                    ScreenToClient(hwnd, &mut at);
                    GetClientRect(hwnd, &mut rc);
                }
                let k = shell::view().map(|v| v.scale).unwrap_or(1.0);
                let rw = rail_width(k, kept()) as i32;
                let (top, w) = (insets(k)[1], rc.right);
                side() != Side::Row && at.y >= top && match side() {
                    Side::Right => at.x >= w - rw,
                    _ => at.x <= rw,
                }
            };
            if on_rail {
                if rail_scroll(-(delta / 120).signum() * 3 * (delta.abs() / 120).max(1)) {
                    refresh();
                }
                return 0;
            }
            let n = st(|s| {
                if s.wheel.signum() * delta.signum() < 0 {
                    s.wheel = 0;
                }
                s.wheel += delta;
                let n = s.wheel / 120;
                s.wheel -= n * 120;
                n
            });
            if n != 0 {
                shell::step(-n);
            }
            0
        }
        WM_ERASEBKGND => 1,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
