use crate::cmd::{self, Cmd};
use crate::paint::{self, DIM, FAINT, INK, Label, Picture, Quad, RAISED, Scene, THEMES, tone, warm, white};
use crate::{block, limit, overlay, shell, store, strip, vault};
use serde_json::json;
use std::cell::RefCell;
use windows_sys::Win32::Foundation::HWND;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Limits,
    Settings,
    Vault,
    Space(Option<usize>),
    Exts,
}

struct Edit {
    index: Option<usize>,
    name: String,
    icon: String,
    tilt: f32,
}

#[derive(Clone, PartialEq)]
enum What {
    Mark(Option<usize>),
    Shortcut(Option<usize>),
}

#[derive(Clone)]
struct Form {
    what: What,
    fields: Vec<String>,
    focus: usize,
    was: Option<(String, String)>,
}

const SPACE_TINTS: [f32; 7] = [-80.0, -44.0, -20.0, 0.0, 28.0, 56.0, 80.0];

#[derive(Clone, PartialEq)]
enum Act {
    HistOpen(String),
    HistDrop(String),
    HistClear,
    HistRange(u8),
    Preload(u64),
    HistSite(String),
    HistDropShown,
    DlFolder,
    DlClear,
    DlToggle(usize),
    DlCancel(usize),
    DlOpen(usize),
    DlReveal(usize),
    DlDrop(usize),
    Close,
    Stay,
    Section(usize),
    Theme(usize),
    Accent(usize),
    Mist,
    Pace(u32),
    Fog(bool),
    Shield,
    Rail(&'static str),
    SpaceEdit(usize),
    SpaceMove(usize, i32),
    SpaceDrop(usize),
    SpaceNew,
    SleepAfter(u64),
    SpaceAfter(u64),
    RamOn,
    RamTrack,
    RamHard,
    CpuOn,
    CpuTrack,
    CpuHard,
    NetOn,
    Net(u32),
    Rebind(usize),
    KeyOn(usize),
    ResetKeys,
    Search(&'static str),
    Sleep(u32),
    Forget(usize),
    SpaceIcon(usize),
    SpaceTint(usize),
    SpaceSave,
    SpaceDelete,
    ExtToggle(usize),
    ExtPin(usize),
    ExtOpen(usize),
    ExtManage,
    ExtMore,
    Flag(&'static str, bool),
    HomeCount(u64),
    Tempo(&'static str, u64),
    HomeShow,
    FormOpen(What),
    FormFocus(usize),
    FormSave,
    FormCancel,
    MarkMove(usize, i32),
    MarkDrop(usize),
    ShortDrop(usize),
    ShortReset,
    SetPin,
    Data(u8, usize),
    NotifyReset,
}

struct State {
    kind: Option<Kind>,
    owner: HWND,
    section: usize,
    zones: Vec<([f32; 4], Act)>,
    hover: Option<usize>,
    drag: Option<(Act, [f32; 4])>,
    bounds: [f32; 4],
    scroll: f32,
    ext_scroll: f32,
    reach: f32,
    capture: Option<usize>,
    edit: Option<Edit>,
    form: Option<Form>,
}

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State {
            kind: None,
            owner: std::ptr::null_mut(),
            section: 0,
            zones: Vec::new(),
            hover: None,
            drag: None,
            bounds: [0.0; 4],
            scroll: 0.0,
            ext_scroll: 0.0,
            reach: 0.0,
            capture: None,
            edit: None,
            form: None,
        })
    };
}

const SECTIONS: [&str; 11] = ["Look", "Layout", "Spaces", "Limits", "Keys", "Search", "Vault", "Bookmarks", "Data", "History", "Downloads"];
const SPANS: [f32; 11] = [2.35, 3.45, 3.45, 3.15, 2.35, 3.35, 2.7, 5.45, 2.35, 3.75, 5.6];
const ENGINES: [(&str, &str); 4] = [("Google", "google"), ("DuckDuckGo", "duckduckgo"), ("Bing", "bing"), ("Brave", "brave")];
const ACCENTS: [&str; 8] = ["#f4c98e", "#ffb070", "#ff5d73", "#ffb3d9", "#b9a4ff", "#6fe3ff", "#d9f28a", "#ffffff"];

struct Build {
    scene: Scene,
    zones: Vec<([f32; 4], Act)>,
    hover: Option<usize>,
    k: f32,
}

fn ink(c: [f32; 3]) -> [u8; 4] {
    [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, 255]
}

fn flag(key: &str, default: bool) -> bool {
    store::setting(key).and_then(|v| v.as_bool()).unwrap_or(default)
}

fn form_of(wanted: fn(&What) -> bool) -> Option<Form> {
    STATE.with(|s| s.borrow().form.clone().filter(|f| wanted(&f.what)))
}

fn mark_of(form: &Form, marks: &[store::Mark]) -> Option<usize> {
    let (name, url) = form.was.as_ref()?;
    let same = |m: &store::Mark| m.name == *name && m.url == *url;
    match form.what {
        What::Mark(Some(i)) if marks.get(i).is_some_and(same) => Some(i),
        _ => marks.iter().position(same),
    }
}

fn cap(form: &Form) -> usize {
    if matches!((&form.what, form.focus), (What::Mark(_), 1) | (What::Shortcut(_), 2)) { 8192 } else { 400 }
}

impl Build {
    fn zone(&mut self, rect: [f32; 4], act: Act) -> bool {
        self.zones.push((rect, act));
        self.hover == Some(self.zones.len() - 1)
    }

    fn text(&mut self, text: &str, x: f32, y: f32, size: f32, color: [u8; 4], width: f32, bold: bool) {
        self.scene.labels.push(Label { text: text.to_string(), x, y, size, color, width, bold, ..Default::default() });
    }

    fn mono(&mut self, text: &str, right: f32, y: f32, size: f32, color: [u8; 4]) {
        let width = text.chars().count() as f32 * size * 0.62;
        self.scene.labels.push(Label { text: text.to_string(), x: right - width, y, size, color, width: width + 8.0, face: 2, ..Default::default() });
    }

    fn toggle(&mut self, x: f32, y: f32, on: bool, act: Act, s: f32) {
        let k = self.k * s;
        let rect = [x, y, 36.0 * k, 22.0 * k];
        let hot = self.zone(rect, act);
        let accent = warm();
        self.scene.quads.push(Quad { rect, fill: if on { tone(accent, 0.42) } else { white(if hot { 0.2 } else { 0.14 }) }, radius: 11.0 * k, ..Default::default() });
        let knob = if on { x + 17.0 * k } else { x + 3.0 * k };
        self.scene.quads.push(Quad { rect: [knob, y + 3.0 * k, 16.0 * k, 16.0 * k], fill: if on { tone(accent, 1.0) } else { [0.65, 0.7, 0.75, 1.0] }, radius: 8.0 * k, ..Default::default() });
    }

    fn hard(&mut self, right: f32, cy: f32, on: bool, act: Act) {
        let k = self.k;
        self.text("Hard limit", right - 60.0 * k, cy, 11.5 * k, DIM, 64.0 * k, false);
        self.toggle(right - 96.0 * k, cy - 8.5 * k, on, act, 0.78);
    }

    fn track(&mut self, x: f32, y: f32, width: f32, fill: f32, notch: Option<f32>, on: bool, act: Act) {
        let k = self.k;
        let rect = [x, y, width, 30.0 * k];
        let hot = self.zone(rect, act);
        self.scene.quads.push(Quad { rect: [x, y + 12.0 * k, width, 6.0 * k], fill: white(0.14), radius: 3.0 * k, ..Default::default() });
        if let Some(p) = notch.filter(|_| on) {
            self.scene.quads.push(Quad { rect: [x + width * p, y + 12.0 * k, width * (1.0 - p), 6.0 * k], fill: tone(warm(), 0.3), radius: 3.0 * k, ..Default::default() });
        }
        self.scene.quads.push(Quad { rect: [x, y + 12.0 * k, (width * fill.clamp(0.0, 1.0)).max(6.0 * k), 6.0 * k], fill: [0.9, 0.93, 0.96, 1.0], radius: 3.0 * k, ..Default::default() });
        if let Some(p) = notch {
            let alpha = if on || hot { 1.0 } else { 0.4 };
            self.scene.quads.push(Quad { rect: [x + width * p - 3.0 * k, y + 4.0 * k, 6.0 * k, 22.0 * k], fill: tone(warm(), alpha), radius: 3.0 * k, ..Default::default() });
        }
    }

    fn slide(&mut self, x: f32, y: f32, width: f32, p: f32, act: Act) {
        let k = self.k;
        let p = p.clamp(0.0, 1.0);
        let hot = self.zone([x - 8.0 * k, y, width + 16.0 * k, 30.0 * k], act);
        self.scene.quads.push(Quad { rect: [x, y + 13.0 * k, width, 4.0 * k], fill: white(0.14), radius: 2.0 * k, ..Default::default() });
        self.scene.quads.push(Quad { rect: [x, y + 13.0 * k, width * p, 4.0 * k], fill: tone(warm(), 0.9), radius: 2.0 * k, ..Default::default() });
        let r = if hot { 9.0 * k } else { 8.0 * k };
        self.scene.quads.push(Quad { rect: [x + width * p - r, y + 15.0 * k - r, r * 2.0, r * 2.0], fill: [0.93, 0.95, 0.97, 1.0], radius: r, ..Default::default() });
    }

    fn seg(&mut self, right: f32, y: f32, options: &[(&str, bool, Act)]) {
        let k = self.k;
        let each = options.iter().map(|o| strip::est(o.0, 12.5 * k) * 1.06 + 30.0 * k).fold(0.0f32, f32::max).round();
        let pad = (3.0 * k).round();
        let total = each * options.len() as f32 + pad * 2.0;
        let tall = (34.0 * k).round();
        let x = (right - total).round();
        let y = (y + 3.0 * k).round();
        self.scene.quads.push(Quad { rect: [x, y, total, tall], fill: [0.0, 0.0, 0.0, 0.24], line: white(0.07), radius: (11.0 * k).round(), border: 1.0, ..Default::default() });
        let mut at = x + pad;
        for (name, on, act) in options.iter() {
            let rect = [at, y + pad, each, tall - pad * 2.0];
            let hot = self.zone(rect, act.clone());
            if *on {
                self.scene.quads.push(Quad { rect, fill: white(0.16), line: white(0.1), radius: (8.0 * k).round(), border: 1.0, ..Default::default() });
            } else if hot {
                self.scene.quads.push(Quad { rect, fill: white(0.06), radius: (8.0 * k).round(), ..Default::default() });
            }
            self.scene.labels.push(Label { text: name.to_string(), x: at + each / 2.0, y: y + tall / 2.0, size: 12.5 * k, color: if *on { INK } else if hot { strip::SOFT } else { strip::HAZE }, width: each, bold: *on, side: 3, ..Default::default() });
            at += each;
        }
    }

    fn sheet_card(&mut self, x: f32, y: f32, w: f32, h: f32, title: &str, note: &str) -> f32 {
        let k = self.k;
        self.scene.quads.push(Quad { rect: [x + 14.0 * k, y + 18.0 * k, w - 28.0 * k, h - 14.0 * k], fill: [0.0, 0.0, 0.0, 0.2], radius: 20.0 * k, soft: 24.0 * k, ..Default::default() });
        self.scene.quads.push(Quad { rect: [x.round(), y.round(), w.round(), h.round()], fill: [0.125, 0.15, 0.195, 0.5], line: white(0.085), radius: (20.0 * k).round(), border: 1.0, ..Default::default() });
        self.text(title, x + 22.0 * k, y + 27.0 * k, 15.0 * k, INK, w - 44.0 * k, true);
        if !note.is_empty() {
            self.text(note, x + 22.0 * k, y + 49.0 * k, 12.5 * k, strip::HAZE, w - 44.0 * k, false);
        }
        y + if note.is_empty() { 49.0 } else { 71.0 } * k
    }

    fn field(&mut self, x: f32, y: f32, w: f32, label: &str, hint: &str) {
        let k = self.k;
        self.scene.quads.push(Quad { rect: [x + 22.0 * k, y.round(), w - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
        if hint.is_empty() {
            self.text(label, x + 22.0 * k, y + 32.0 * k, 14.0 * k, INK, w * 0.5, false);
        } else {
            self.text(label, x + 22.0 * k, y + 23.0 * k, 14.0 * k, INK, w * 0.5, false);
            self.text(hint, x + 22.0 * k, y + 43.0 * k, 12.0 * k, strip::HAZE, w * 0.56, false);
        }
    }

    fn tool(&mut self, rect: [f32; 4], icon: &str, act: Act, on: bool, red: bool) {
        let k = self.k;
        if !on {
            strip::ico(&mut self.scene, icon, rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0, 14.0 * k, strip::faded(strip::HAZE, 0.3), 0, 0);
            return;
        }
        let hot = self.zone(rect, act);
        if hot {
            self.scene.quads.push(Quad { rect, fill: if red { [0.86, 0.22, 0.28, 0.2] } else { white(0.09) }, radius: (9.0 * k).round(), ..Default::default() });
        }
        strip::ico(&mut self.scene, icon, rect[0] + rect[2] / 2.0, rect[1] + rect[3] / 2.0, 14.0 * k, if hot && red { [247, 150, 160, 255] } else if hot { INK } else { strip::HAZE }, 0, 0);
    }

    fn pill_w(&self, icon: &str, label: &str) -> f32 {
        ((if icon.is_empty() { 28.0 } else { 50.0 }) * self.k + strip::est(label, 12.5 * self.k) * 1.06).round()
    }

    fn button(&mut self, x: f32, y: f32, label: &str, act: Act) -> f32 {
        let k = self.k;
        let w = (strip::est(label, 13.0 * k) * 1.1 + 36.0 * k).round();
        let rect = [x.round(), y.round(), w, (34.0 * k).round()];
        let hot = self.zone(rect, act);
        let accent = warm();
        let lift = if hot { 1.08 } else { 1.0 };
        self.scene.quads.push(Quad { rect, fill: [(accent[0] * lift).min(1.0), (accent[1] * lift).min(1.0), (accent[2] * lift).min(1.0), 1.0], radius: (9.0 * k).round(), ..Default::default() });
        self.scene.labels.push(Label { text: label.to_string(), x: rect[0] + w / 2.0, y: rect[1] + rect[3] / 2.0, size: 13.0 * k, color: [18, 22, 28, 255], width: w, bold: true, side: 3, ..Default::default() });
        w
    }

    fn input(&mut self, rect: [f32; 4], value: &str, hint: &str, on: bool, act: Act) {
        let k = self.k;
        let hot = self.zone(rect, act);
        self.scene.quads.push(Quad { rect, fill: white(if on { 0.09 } else if hot { 0.08 } else { 0.06 }), line: if on { tone(warm(), 0.75) } else { white(0.09) }, radius: (10.0 * k).round(), border: if on { 1.5 } else { 1.0 }, ..Default::default() });
        let tx = rect[0] + (12.0 * k).round();
        let cy = rect[1] + rect[3] / 2.0;
        let room = rect[2] - 26.0 * k;
        let mut at = value.len();
        let mut wide = 0.0;
        for (i, c) in value.char_indices().rev() {
            wide += strip::est(&value[i..i + c.len_utf8()], 13.5 * k) * 1.04;
            if wide > room && at < value.len() {
                break;
            }
            at = i;
        }
        let shown = &value[at..];
        if value.is_empty() {
            self.text(hint, tx, cy, 13.0 * k, FAINT, room, false);
        } else {
            self.text(shown, tx, cy, 13.5 * k, INK, room + 12.0 * k, false);
        }
        if on {
            let caret = tx + if value.is_empty() { 0.0 } else { strip::est(shown, 13.5 * k) * 1.04 + 2.0 * k };
            self.scene.quads.push(Quad { rect: [caret.round(), rect[1] + (9.0 * k).round(), (1.5 * k).max(1.0), rect[3] - (18.0 * k).round()], fill: tone(warm(), 0.9), ..Default::default() });
        }
    }

    fn form(&mut self, x: f32, y: f32, w: f32, form: &Form) {
        let k = self.k;
        let (x, w) = ((x + 22.0 * k).round(), (w - 44.0 * k).round());
        let tall = (36.0 * k).round();
        let space = (8.0 * k).round();
        let layout: Vec<([f32; 4], &str)> = match form.what {
            What::Shortcut(_) => {
                let kw = (150.0 * k).round();
                vec![([x, y, kw, tall], "Keyword, like yt"), ([x + kw + space, y, w - kw - space, tall], "Name"), ([x, y + tall + space, w, tall], "Search address. Put %s where the words go")]
            }
            What::Mark(_) => vec![([x, y, w, tall], "Name"), ([x, y + tall + space, w, tall], "Address")],
        };
        for (i, (rect, hint)) in layout.iter().enumerate() {
            self.input(*rect, form.fields.get(i).map(String::as_str).unwrap_or(""), hint, form.focus == i, Act::FormFocus(i));
        }
        let by = y + (tall + space) * 2.0 + (2.0 * k).round();
        let used = self.button(x, by, "Save", Act::FormSave);
        let more = self.pill(x + used + space, by, "", "Cancel", Act::FormCancel);
        self.text("Tab moves between boxes, Enter saves", x + used + more + space * 3.0, by + 17.0 * k, 12.0 * k, strip::HAZE, w - used - more - space * 3.0, false);
    }

    fn mock(&mut self, art: [f32; 4], kind: u8, on: bool) {
        let k = self.k;
        let r = |v: f32| (v * k).round();
        self.scene.quads.push(Quad { rect: art, fill: [0.0, 0.0, 0.0, 0.26], line: if on { tone(warm(), 0.9) } else { white(0.1) }, radius: r(12.0), border: if on { 1.5 } else { 1.0 }, ..Default::default() });
        let (ix, iy, iw, ih) = (art[0] + r(10.0), art[1] + r(10.0), art[2] - r(20.0), art[3] - r(20.0));
        for i in 0..3 {
            self.scene.quads.push(Quad { rect: [ix + i as f32 * r(26.0), iy, r(22.0), r(5.0)], fill: white(if i == 0 { 0.55 } else { 0.2 }), radius: r(2.5), ..Default::default() });
        }
        self.scene.quads.push(Quad { rect: [ix, iy + r(9.0), iw, r(6.0)], fill: white(0.16), radius: r(3.0), ..Default::default() });
        let lit = if on { tone(warm(), 0.95) } else { white(0.5) };
        let page = white(0.1);
        let by = iy + r(20.0);
        let bh = ih - r(20.0);
        if kind == 2 {
            for i in 0..4 {
                self.scene.quads.push(Quad { rect: [ix + i as f32 * r(24.0), by, r(20.0), r(6.0)], fill: lit, radius: r(3.0), ..Default::default() });
            }
            self.scene.quads.push(Quad { rect: [ix, by + r(11.0), iw, bh - r(11.0)], fill: page, radius: r(4.0), ..Default::default() });
            return;
        }
        let rw = r(16.0);
        let rx = if kind == 0 { ix + iw - rw } else { ix };
        self.scene.quads.push(Quad { rect: [rx, by, rw, bh], fill: lit, radius: r(4.0), ..Default::default() });
        for i in 0..3 {
            self.scene.quads.push(Quad { rect: [rx + r(5.0), by + r(5.0) + i as f32 * r(10.0), r(6.0), r(6.0)], fill: [0.05, 0.06, 0.08, 0.6], radius: r(2.0), ..Default::default() });
        }
        self.scene.quads.push(Quad { rect: [if kind == 0 { ix } else { ix + rw + r(4.0) }, by, iw - rw - r(4.0), bh], fill: page, radius: r(4.0), ..Default::default() });
    }

    fn pill(&mut self, x: f32, y: f32, icon: &str, label: &str, act: Act) -> f32 {
        let k = self.k;
        let w = self.pill_w(icon, label);
        let rect = [x.round(), y.round(), w, (34.0 * k).round()];
        let hot = self.zone(rect, act);
        self.scene.quads.push(Quad { rect, fill: white(if hot { 0.14 } else { 0.08 }), radius: (9.0 * k).round(), ..Default::default() });
        let mut tx = rect[0] + 14.0 * k;
        if !icon.is_empty() {
            strip::ico(&mut self.scene, icon, rect[0] + (21.0 * k).round(), rect[1] + rect[3] / 2.0, 14.0 * k, strip::SOFT, 0, 0);
            tx = rect[0] + 36.0 * k;
        }
        self.text(label, tx, rect[1] + rect[3] / 2.0, 12.5 * k, INK, w, false);
        w
    }

    fn limit_card(&mut self, rect: [f32; 4], on: bool, glass: bool) {
        if !glass {
            return self.card(rect, on);
        }
        let k = self.k;
        let [x, y, w, h] = rect;
        self.scene.quads.push(Quad { rect: [x + 14.0 * k, y + 18.0 * k, w - 28.0 * k, h - 14.0 * k], fill: [0.0, 0.0, 0.0, 0.2], radius: 20.0 * k, soft: 24.0 * k, ..Default::default() });
        self.scene.quads.push(Quad { rect: [x.round(), y.round(), w.round(), h.round()], fill: [0.125, 0.15, 0.195, 0.5], line: if on { tone(warm(), 0.35) } else { white(0.085) }, radius: (20.0 * k).round(), border: 1.0, ..Default::default() });
    }

    fn card(&mut self, rect: [f32; 4], on: bool) {
        self.scene.quads.push(Quad {
            rect,
            fill: white(0.045),
            line: if on { tone(warm(), 0.3) } else { white(0.05) },
            radius: 14.0 * self.k,
            border: 1.0,
            ..Default::default()
        });
    }

    fn row(&mut self, name: &str, x: f32, y: f32, width: f32) {
        let k = self.k;
        self.scene.quads.push(Quad { rect: [x, y + 58.0 * k, width, 1.0], fill: white(0.07), ..Default::default() });
        self.text(name, x, y + 28.0 * k, 14.5 * k, INK, 280.0 * k, true);
    }

    fn pic(&mut self, x: f32, y: f32, kind: u8, name: &str, on: bool, act: Act) {
        let k = self.k;
        let rect = [x, y, 170.0 * k, 148.0 * k];
        let hot = self.zone(rect, act);
        if on || hot {
            self.scene.quads.push(Quad { rect, fill: white(if on { 0.07 } else { 0.035 }), radius: 14.0 * k, ..Default::default() });
        }
        let (ix, iy) = (x + 8.0 * k, y + 8.0 * k);
        self.scene.quads.push(Quad {
            rect: [ix, iy, 154.0 * k, 100.0 * k],
            fill: [0.04, 0.05, 0.07, 1.0],
            line: if on { tone(warm(), 0.95) } else { white(0.08) },
            radius: 10.0 * k,
            border: if on { 1.5 } else { 1.0 },
            ..Default::default()
        });
        let page = white(0.1);
        let bar = |i: usize| if i == 0 { tone(warm(), 1.0) } else { white(0.5) };
        match kind {
            1 => {
                for i in 0..3 {
                    self.scene.quads.push(Quad { rect: [ix + 10.0 * k, iy + 12.0 * k + i as f32 * 13.0 * k, 30.0 * k, 5.0 * k], fill: bar(i), radius: 2.0 * k, ..Default::default() });
                }
                self.scene.quads.push(Quad { rect: [ix + 48.0 * k, iy + 8.0 * k, 98.0 * k, 84.0 * k], fill: page, radius: 6.0 * k, ..Default::default() });
            }
            3 => {
                for i in 0..3 {
                    self.scene.quads.push(Quad { rect: [ix + 10.0 * k + i as f32 * 14.0 * k, iy + 8.0 * k, 4.0 * k, 4.0 * k], fill: bar(i), radius: 2.0 * k, ..Default::default() });
                }
                self.scene.quads.push(Quad { rect: [ix + 8.0 * k, iy + 18.0 * k, 138.0 * k, 74.0 * k], fill: page, radius: 6.0 * k, ..Default::default() });
            }
            _ => {
                for i in 0..3 {
                    self.scene.quads.push(Quad { rect: [ix + 10.0 * k + i as f32 * 30.0 * k, iy + 10.0 * k, 24.0 * k, 4.0 * k], fill: bar(i), radius: 2.0 * k, ..Default::default() });
                }
                self.scene.quads.push(Quad { rect: [ix + 8.0 * k, iy + 22.0 * k, 138.0 * k, 70.0 * k], fill: page, radius: 6.0 * k, ..Default::default() });
            }
        }
        self.text(name, x + 10.0 * k, y + 128.0 * k, 12.5 * k, if on { INK } else { DIM }, 360.0 * k, on);
    }
}

pub fn active() -> bool {
    STATE.with(|s| s.borrow().kind.is_some()) && owned()
}

pub fn exts_open() -> bool {
    STATE.with(|s| s.borrow().kind) == Some(Kind::Exts)
}

fn owned() -> bool {
    STATE.with(|s| s.borrow().owner) == shell::window()
}

thread_local! {
    static QUERY: RefCell<String> = const { RefCell::new(String::new()) };
    static SITE: RefCell<String> = const { RefCell::new(String::new()) };
    static RANGE: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

pub fn page() -> usize {
    STATE.with(|s| s.borrow().section)
}

pub fn page_meta() -> (&'static str, &'static str) {
    match page() {
        9 => ("nisli://history", "History"),
        10 => ("nisli://downloads", "Downloads"),
        _ => ("nisli://settings", "Settings"),
    }
}

pub fn from_url(url: &str) {
    let want = if url.starts_with("nisli://history") {
        9
    } else if url.starts_with("nisli://downloads") {
        10
    } else if page() >= 9 {
        0
    } else {
        return;
    };
    if page() != want {
        section(want);
    }
}

pub fn redraw_page(index: usize) {
    if settings_open() && page() == index && shell::settings_active() {
        draw();
    }
}

fn searching() -> bool {
    settings_open() && page() == 9 && STATE.with(|s| s.borrow().form.is_none())
}

pub fn settings_open() -> bool {
    STATE.with(|s| s.borrow().kind) == Some(Kind::Settings) && owned()
}

pub fn section(index: usize) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.section = index.min(SECTIONS.len() - 1);
        s.scroll = 0.0;
        s.capture = None;
        s.form = None;
    });
    shell::retitle_own();
}

pub fn open(kind: Kind) {
    let owner = STATE.with(|s| s.borrow().owner);
    if !owner.is_null() && owner != shell::window() {
        let _scope = shell::enter(owner);
        paint::edit(|s| {
            s.menu.set(false);
        });
    }
    let edit = match kind {
        Kind::Space(index) => Some(match index.and_then(|i| shell::space_info(i).map(|info| (i, info))) {
            Some((i, (name, icon, tilt))) => Edit { index: Some(i), name, icon, tilt },
            None => {
                let count = shell::space_count();
                Edit {
                    index: None,
                    name: String::new(),
                    icon: crate::lucide::SPACES[(count * 5 + 4) % crate::lucide::SPACES.len()].to_string(),
                    tilt: SPACE_TINTS[(count * 3) % SPACE_TINTS.len()],
                }
            }
        }),
        _ => None,
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if kind == Kind::Exts {
            s.ext_scroll = 0.0;
        }
        s.edit = edit;
        s.kind = Some(kind);
        s.owner = shell::window();
        s.hover = None;
        s.drag = None;
        s.capture = None;
        if kind != Kind::Settings {
            s.form = None;
        }
    });
    if kind == Kind::Settings {
        shell::fetch_icons();
    }
}

pub fn clear() {
    if !owned() {
        return;
    }
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.kind = None;
        s.owner = std::ptr::null_mut();
        s.drag = None;
        s.capture = None;
    });
    vault::reset();
}

pub fn under() -> Scene {
    let Some((size, k)) = paint::edit(|s| (s.over_size, s.scale)) else {
        return Scene::default();
    };
    let (section, scroll) = STATE.with(|s| {
        let s = s.borrow();
        (s.section, s.scroll)
    });
    let mut b = Build { scene: Scene::default(), zones: Vec::new(), hover: None, k };
    settings(&mut b, size.0 as f32, size.1 as f32, section, scroll, None);
    b.scene
}

pub fn draw() {
    let Some((size, k)) = paint::edit(|s| (s.over_size, s.scale)) else {
        return;
    };
    let Some((kind, section, hover, scroll, ext_scroll, capture)) = STATE.with(|s| {
        let s = s.borrow();
        s.kind.map(|kind| (kind, s.section, s.hover, s.scroll, s.ext_scroll, s.capture))
    }) else {
        return;
    };
    let (w, h) = (size.0 as f32, size.1 as f32);
    let mut b = Build { scene: Scene::default(), zones: Vec::new(), hover, k };
    if !matches!(kind, Kind::Settings | Kind::Vault) && shell::settings_active() {
        settings(&mut b, w, h, section, scroll, None);
        b.zones.clear();
    }
    let (bounds, reach) = match kind {
        Kind::Limits => (limits(&mut b, w, h), 0.0),
        Kind::Settings => settings(&mut b, w, h, section, scroll, capture),
        Kind::Vault => (pad(&mut b, w, h), 0.0),
        Kind::Space(_) => (space_editor(&mut b, w, h), 0.0),
        Kind::Exts => extensions(&mut b, w, h, ext_scroll),
    };
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.zones = b.zones;
        s.bounds = bounds;
        s.reach = reach;
        match kind {
            Kind::Settings => s.scroll = s.scroll.clamp(0.0, reach),
            Kind::Exts => s.ext_scroll = s.ext_scroll.clamp(0.0, reach),
            _ => {}
        }
    });
    paint::edit(|s| {
        s.menu_scene = b.scene;
        s.menu_dirty = true;
    });
}

fn extensions(b: &mut Build, w: f32, h: f32, scroll: f32) -> ([f32; 4], f32) {
    let k = b.k;
    let top = strip::top(k) as f32;
    let list = crate::exts::live();
    let pw = (348.0 * k).round();
    let row = (34.0 * k).round();
    let head = (56.0 * k).round();
    let foot = (60.0 * k).round();
    let room = ((h - top - 26.0 * k - head - foot) / row).floor().max(1.0) as usize;
    let fit = list.len().min(room);
    let reach = list.len().saturating_sub(room) as f32 * row;
    let first = ((scroll.min(reach) / row).round() as usize).min(list.len().saturating_sub(fit));
    let ph = head + fit.max(1) as f32 * row + foot;
    let stage = shell::stage();
    let (x, y) = match strip::side() {
        strip::Side::Right => (stage[0] + stage[2] - 12.0 * k - pw - crate::overlay::rail_gap(k), (h - ph - 14.0 * k).max(top + 6.0 * k)),
        strip::Side::Left => (stage[0] + 12.0 * k + crate::overlay::rail_gap(k), (h - ph - 14.0 * k).max(top + 6.0 * k)),
        strip::Side::Row => (w - 14.0 * k - pw, top + 6.0 * k),
    };
    let (x, y) = (x.round(), y.round());
    b.scene.quads.push(Quad { rect: [x + 8.0 * k, y + 20.0 * k, pw - 16.0 * k, ph - 10.0 * k], fill: [0.0, 0.0, 0.0, 0.62], radius: 20.0 * k, soft: 34.0 * k, ..Default::default() });
    b.scene.quads.push(Quad { rect: [x, y, pw, ph], fill: [0.075, 0.092, 0.118, 0.97], line: white(0.1), radius: (20.0 * k).round(), border: 1.0, ..Default::default() });
    b.text("Extensions", x + 20.0 * k, y + 30.0 * k, 17.0 * k, INK, 200.0 * k, true);
    let on = list.iter().filter(|e| e.on).count();
    b.scene.labels.push(Label { text: format!("{on} of {} on", list.len()), x: x + pw - 20.0 * k, y: y + 31.0 * k, size: 12.0 * k, color: strip::HAZE, width: 140.0 * k, side: 4, ..Default::default() });
    if list.is_empty() {
        b.text("No extensions yet", x + 20.0 * k, y + head + row / 2.0, 12.5 * k, strip::HAZE, pw - 40.0 * k, false);
    }
    for (n, ext) in list.iter().enumerate().skip(first).take(fit) {
        let ry = y + head + (n - first) as f32 * row;
        let line = [x + 12.0 * k, ry, pw - 24.0 * k - 72.0 * k, row];
        if ext.on && b.zone(line, Act::ExtOpen(n)) {
            b.scene.quads.push(Quad { rect: line, fill: white(0.07), radius: (9.0 * k).round(), ..Default::default() });
        }
        let side = (20.0 * k).round();
        let key = crate::exts::icon_key(&ext.id);
        let cx = (x + 20.0 * k + side / 2.0).round();
        let cy = (ry + row / 2.0).round();
        strip::site(&mut b.scene, key, &ext.name, cx, cy, side, 0);
        if !ext.on {
            b.scene.quads.push(Quad { rect: [cx - side / 2.0, cy - side / 2.0, side, side], fill: [0.075, 0.092, 0.118, 0.55], radius: (5.0 * k).round(), ..Default::default() });
        }
        b.text(&ext.name, x + 48.0 * k, ry + row / 2.0, 12.5 * k, if ext.on { INK } else { strip::HAZE }, pw - 48.0 * k - 96.0 * k, false);
        let pin = [x + pw - 20.0 * k - 30.0 * k - 30.0 * k, ry + (row - 26.0 * k) / 2.0, 26.0 * k, 26.0 * k];
        let pinned = crate::exts::is_pinned(&ext.id);
        let hot = b.zone(pin, Act::ExtPin(n));
        if hot {
            b.scene.quads.push(Quad { rect: pin, fill: white(0.1), radius: (8.0 * k).round(), ..Default::default() });
        }
        strip::ico(&mut b.scene, "pin", pin[0] + pin[2] / 2.0, pin[1] + pin[3] / 2.0, 14.0 * k, if pinned { strip::tone_u8(warm()) } else if hot { INK } else { strip::HAZE }, 0, 0);
        b.toggle(x + pw - 20.0 * k - 30.0 * k, ry + (row - 18.0 * k) / 2.0, ext.on, Act::ExtToggle(n), 0.83);
    }
    if reach > 0.0 {
        let track = fit as f32 * row;
        let thumb = (track * fit as f32 / list.len() as f32).max(24.0 * k);
        let at = (track - thumb) * (first as f32 * row / reach).clamp(0.0, 1.0);
        b.scene.quads.push(Quad { rect: [x + pw - 7.0 * k, y + head + at, 3.0 * k, thumb], fill: white(0.22), radius: 1.5 * k, ..Default::default() });
    }
    let by = y + head + fit.max(1) as f32 * row + 12.0 * k;
    let used = b.pill(x + 20.0 * k, by, "", "Get more extensions", Act::ExtMore);
    b.pill(x + 20.0 * k + used + 8.0 * k, by, "", "Manage", Act::ExtManage);
    ([x, y, pw, ph], reach)
}

fn space_editor(b: &mut Build, w: f32, h: f32) -> [f32; 4] {
    let k = b.k;
    let Some((index, name, icon, tilt)) = STATE.with(|s| s.borrow().edit.as_ref().map(|e| (e.index, e.name.clone(), e.icon.clone(), e.tilt))) else {
        return [0.0; 4];
    };
    let top = strip::top(k) as f32;
    let (pw, ph) = ((304.0 * k).round(), (344.0 * k).round());
    let wide = strip::rail_width(k, true);
    let (x, y) = match strip::side() {
        strip::Side::Right => (w - wide - 16.0 * k - pw, top + 14.0 * k),
        strip::Side::Left => (wide + 16.0 * k, top + 14.0 * k),
        strip::Side::Row => (12.0 * k, top + 8.0 * k),
    };
    let x = x.clamp(8.0 * k, (w - pw - 8.0 * k).max(8.0 * k)).round();
    let y = y.min(h - ph - 8.0 * k).max(8.0 * k).round();
    let pad = (17.0 * k).round();
    b.scene.quads.push(Quad { rect: [x + 8.0 * k, y + 20.0 * k, pw - 16.0 * k, ph - 10.0 * k], fill: [0.0, 0.0, 0.0, 0.62], radius: 20.0 * k, soft: 34.0 * k, ..Default::default() });
    b.scene.quads.push(Quad { rect: [x, y, pw, ph], fill: [0.075, 0.092, 0.118, 0.97], line: white(0.1), radius: (20.0 * k).round(), border: 1.0, ..Default::default() });
    b.text(if index.is_some() { "Edit workspace" } else { "New workspace" }, x + pad, y + 27.0 * k, 15.0 * k, INK, 240.0 * k, true);
    let side = (38.0 * k).round();
    let fy = y + (44.0 * k).round();
    strip::chip(&mut b.scene, tilt, &icon, [x + pad, fy, side, side], true, k);
    let field = [x + pad + side + (10.0 * k).round(), fy, pw - pad * 2.0 - side - (10.0 * k).round(), side];
    b.scene.quads.push(Quad { rect: field, fill: white(0.08), line: tone(warm(), 0.7), radius: (11.0 * k).round(), border: 1.5, ..Default::default() });
    let tx = field[0] + (12.0 * k).round();
    if name.is_empty() {
        b.text("Name", tx, fy + side / 2.0, 14.0 * k, FAINT, field[2] - 24.0 * k, false);
    } else {
        b.text(&name, tx, fy + side / 2.0, 14.0 * k, INK, field[2] - 24.0 * k, true);
    }
    let caret = (tx + if name.is_empty() { 0.0 } else { strip::est(&name, 14.0 * k) * 1.04 + 2.0 * k }).min(field[0] + field[2] - 10.0 * k);
    b.scene.quads.push(Quad { rect: [caret.round(), fy + (10.0 * k).round(), (1.5 * k).max(1.0), side - (20.0 * k).round()], fill: tone(warm(), 0.9), ..Default::default() });
    b.text("Icon", x + pad + 2.0 * k, y + 104.0 * k, 11.5 * k, strip::HAZE, 100.0 * k, true);
    let cell = (32.0 * k).round();
    let step = cell + (2.0 * k).round();
    let gy = y + (116.0 * k).round();
    for (n, glyph) in crate::lucide::SPACES.iter().enumerate() {
        let rect = [x + pad + (n % 8) as f32 * step, gy + (n / 8) as f32 * step, cell, cell];
        let on = *glyph == icon;
        let hot = b.zone(rect, Act::SpaceIcon(n));
        if on {
            b.scene.quads.push(Quad { rect, fill: tone(warm(), 0.2), radius: (9.0 * k).round(), ..Default::default() });
        } else if hot {
            b.scene.quads.push(Quad { rect, fill: white(0.08), radius: (9.0 * k).round(), ..Default::default() });
        }
        strip::ico(&mut b.scene, glyph, rect[0] + cell / 2.0, rect[1] + cell / 2.0, 16.0 * k, if on { ink(warm()) } else if hot { INK } else { strip::SOFT }, 0, 0);
    }
    b.text("Fog tint", x + pad + 2.0 * k, y + 236.0 * k, 11.5 * k, strip::HAZE, 100.0 * k, true);
    let dot = (24.0 * k).round();
    let ty = y + (248.0 * k).round();
    for (n, off) in SPACE_TINTS.iter().enumerate() {
        let rect = [x + pad + (3.0 * k).round() + n as f32 * (dot + (9.0 * k).round()), ty, dot, dot];
        let color = paint::hsl(paint::hue() + off, 0.46, 0.7);
        let hot = b.zone(rect, Act::SpaceTint(n));
        if (off - tilt).abs() < 0.5 {
            let grow = (4.0 * k).round();
            b.scene.quads.push(Quad { rect: [rect[0] - grow, rect[1] - grow, dot + grow * 2.0, dot + grow * 2.0], line: tone(color, 1.0), radius: dot / 2.0 + grow, border: 1.5, ..Default::default() });
        }
        let swell = if hot { (2.0 * k).round() } else { 0.0 };
        b.scene.quads.push(Quad { rect: [rect[0] - swell, rect[1] - swell, dot + swell * 2.0, dot + swell * 2.0], fill: tone(color, 1.0), radius: dot / 2.0 + swell, ..Default::default() });
    }
    let by = y + (293.0 * k).round();
    let bh = (34.0 * k).round();
    let label = if index.is_some() { "Save" } else { "Create" };
    let bw = (strip::est(label, 13.5 * k) * 1.1 + 40.0 * k).round();
    let ok = [x + pw - pad - bw, by, bw, bh];
    let hot = b.zone(ok, Act::SpaceSave);
    let accent = warm();
    let lift = if hot { 1.08 } else { 1.0 };
    b.scene.quads.push(Quad { rect: ok, fill: [(accent[0] * lift).min(1.0), (accent[1] * lift).min(1.0), (accent[2] * lift).min(1.0), 1.0], radius: (10.0 * k).round(), ..Default::default() });
    b.scene.labels.push(Label { text: label.to_string(), x: ok[0] + bw / 2.0, y: by + bh / 2.0, size: 13.5 * k, color: [18, 22, 28, 255], width: bw, bold: true, side: 3, ..Default::default() });
    if index.is_some() && shell::space_count() > 1 {
        let dw = (strip::est("Delete", 12.5 * k) * 1.1 + 40.0 * k).round();
        let del = [x + pad, by, dw, bh];
        if b.zone(del, Act::SpaceDelete) {
            b.scene.quads.push(Quad { rect: del, fill: [0.86, 0.22, 0.28, 0.2], radius: (10.0 * k).round(), ..Default::default() });
        }
        let red = [247, 150, 160, 255];
        strip::ico(&mut b.scene, "trash-2", del[0] + (17.0 * k).round(), by + bh / 2.0, 14.0 * k, red, 0, 0);
        b.text("Delete", del[0] + (31.0 * k).round(), by + bh / 2.0, 12.5 * k, red, dw, false);
    }
    [x, y, pw, ph]
}

fn save_space() {
    let Some(edit) = STATE.with(|s| s.borrow_mut().edit.take()) else {
        return;
    };
    overlay::close();
    match edit.index {
        Some(i) => shell::edit_space(i, &edit.name, &edit.icon, edit.tilt),
        None => shell::new_space(&edit.name, &edit.icon, Some(edit.tilt)),
    }
}

fn save_form() {
    let Some(form) = STATE.with(|s| s.borrow().form.clone()) else {
        return;
    };
    let field = |i: usize| form.fields.get(i).map(|f| f.trim().to_string()).unwrap_or_default();
    let done = match &form.what {
        What::Mark(index) => {
            let at = mark_of(&form, &store::marks());
            if index.is_some() && at.is_none() {
                overlay::toast("That bookmark was removed");
                STATE.with(|s| s.borrow_mut().form = None);
                return;
            }
            let ok = store::edit_mark(at, &field(0), &field(1));
            if ok {
                shell::refetch_icons();
                shell::refresh_all();
            } else {
                overlay::toast("Type an address first");
            }
            ok
        }
        What::Shortcut(index) => {
            let word = field(0).to_lowercase();
            let mut url = field(2);
            let mut list = shell::shortcuts();
            let taken = list.iter().enumerate().any(|(i, row)| row.0 == word && Some(i) != *index);
            if word.is_empty() || word.contains(' ') {
                overlay::toast("The keyword is one short word, like yt");
                false
            } else if taken {
                overlay::toast(&format!("{word} is already a keyword"));
                false
            } else if url.is_empty() {
                overlay::toast("Paste the address of that site's search page");
                false
            } else {
                if !url.contains("://") {
                    url = format!("https://{url}");
                }
                let name = if field(1).is_empty() { store::label(&store::Mark { name: String::new(), url: url.clone(), kids: Vec::new() }) } else { field(1) };
                match index.and_then(|i| list.get_mut(i)) {
                    Some(row) => *row = (word, name, url),
                    None => list.push((word, name, url)),
                }
                shell::set_shortcuts(&list);
                shell::refetch_icons();
                true
            }
        }
    };
    if done {
        STATE.with(|s| s.borrow_mut().form = None);
    }
}

pub fn typed(c: char) {
    if searching() {
        QUERY.with(|q| {
            let mut q = q.borrow_mut();
            if q.chars().count() < 120 {
                q.push(c);
            }
        });
        STATE.with(|s| s.borrow_mut().scroll = 0.0);
        return draw();
    }
    let filled = STATE.with(|s| {
        let mut s = s.borrow_mut();
        match s.form.as_mut() {
            Some(form) => {
                let at = form.focus;
                let most = cap(form);
                if let Some(field) = form.fields.get_mut(at).filter(|f| f.chars().count() < most) {
                    field.push(c);
                }
                true
            }
            None => false,
        }
    });
    if filled {
        return draw();
    }
    let changed = STATE.with(|s| {
        let mut s = s.borrow_mut();
        match s.edit.as_mut() {
            Some(edit) if edit.name.chars().count() < 18 => {
                edit.name.push(c);
                true
            }
            _ => false,
        }
    });
    if changed {
        draw();
    }
}

fn memory_block(b: &mut Build, x: f32, y: f32, width: f32, glass: bool) -> f32 {
    let k = b.k;
    let pad = if glass { 22.0 * k } else { 14.0 * k };
    let lift = if glass { 6.0 * k } else { 0.0 };
    let (mb, _) = shell::load();
    let limit = store::limit();
    let on = limit > 0;
    b.limit_card([x, y, width, 122.0 * k + lift * 2.0], on, glass);
    b.text("Memory", x + pad, y + lift + 23.0 * k, 13.5 * k, INK, 120.0 * k, true);
    b.mono(&format!("{:.2} GB", mb as f32 / 1024.0), x + width - pad - 48.0 * k, y + lift + 23.0 * k, 18.0 * k, INK);
    b.toggle(x + width - pad - 36.0 * k, y + lift + 12.0 * k, on, Act::RamOn, 1.0);
    let mark = if on { limit } else { 1536 } as f32 / 4096.0;
    b.track(x + pad, y + lift + 42.0 * k, width - pad * 2.0, mb as f32 / 4096.0, Some(mark), on, Act::RamTrack);
    let note = if on { format!("Tabs go to sleep above {:.1} GB", limit as f32 / 1024.0) } else { "No limit. Drag the bar to set one.".to_string() };
    b.text(&note, x + pad, y + lift + 98.0 * k, 11.5 * k, FAINT, width - 136.0 * k, false);
    b.hard(x + width - pad, y + lift + 98.0 * k, limit::flag("ram_hard"), Act::RamHard);
    122.0 * k + lift * 2.0
}

fn cpu_block(b: &mut Build, x: f32, y: f32, width: f32, glass: bool) -> f32 {
    let k = b.k;
    let pad = if glass { 22.0 * k } else { 14.0 * k };
    let lift = if glass { 6.0 * k } else { 0.0 };
    let (_, cpu) = shell::load();
    let on = limit::flag("cpu_on") && limit::ready();
    let cap = limit::cpu();
    b.limit_card([x, y, width, 122.0 * k + lift * 2.0], on, glass);
    b.text("Processor", x + pad, y + lift + 23.0 * k, 13.5 * k, INK, 120.0 * k, true);
    b.mono(&format!("{cpu:.0}%"), x + width - pad - 48.0 * k, y + lift + 23.0 * k, 18.0 * k, INK);
    b.toggle(x + width - pad - 36.0 * k, y + lift + 12.0 * k, on, Act::CpuOn, 1.0);
    b.track(x + pad, y + lift + 42.0 * k, width - pad * 2.0, cpu / 100.0, Some(cap as f32 / 100.0), on, Act::CpuTrack);
    let note = if !limit::ready() {
        "Not available on this system".to_string()
    } else if on {
        format!("Held under {cap}%")
    } else {
        "No limit. Drag the bar to set one.".to_string()
    };
    b.text(&note, x + pad, y + lift + 98.0 * k, 11.5 * k, FAINT, width - 136.0 * k, false);
    b.hard(x + width - pad, y + lift + 98.0 * k, limit::flag("cpu_hard"), Act::CpuHard);
    122.0 * k + lift * 2.0
}

fn net_block(b: &mut Build, x: f32, y: f32, width: f32, glass: bool) -> f32 {
    let k = b.k;
    let pad = if glass { 22.0 * k } else { 14.0 * k };
    let lift = if glass { 6.0 * k } else { 0.0 };
    let on = limit::flag("net_on");
    b.limit_card([x, y, width, 106.0 * k + lift * 2.0], on, glass);
    b.text("Network", x + pad, y + lift + 23.0 * k, 13.5 * k, INK, 120.0 * k, true);
    b.mono(if on { limit::speed() } else { "Full speed" }, x + width - pad - 48.0 * k, y + lift + 23.0 * k, 13.0 * k, INK);
    b.toggle(x + width - pad - 36.0 * k, y + lift + 12.0 * k, on, Act::NetOn, 1.0);
    b.text(if on { "Each page loads no faster than this" } else { "No limit" }, x + pad, y + lift + 50.0 * k, 11.5 * k, FAINT, width - pad * 2.0, false);
    let gap = 6.0 * k;
    let cw = (width - pad * 2.0 - gap * 4.0) / 5.0;
    let now = limit::net();
    for (i, (name, kb)) in limit::SPEEDS.iter().enumerate() {
        let rect = [x + pad + i as f32 * (cw + gap), y + lift + 66.0 * k, cw, 28.0 * k];
        let hot = b.zone(rect, Act::Net(*kb));
        let chosen = *kb == now;
        b.scene.quads.push(Quad {
            rect,
            fill: white(if chosen { 0.16 } else if hot { 0.09 } else { 0.05 }),
            line: if chosen && on { tone(warm(), 0.5) } else { white(0.0) },
            radius: 8.0 * k,
            border: 1.0,
            ..Default::default()
        });
        b.scene.labels.push(Label { text: name.to_string(), x: rect[0] + cw / 2.0, y: rect[1] + 14.0 * k, size: 11.0 * k, color: if chosen { INK } else { DIM }, width: cw, side: 3, ..Default::default() });
    }
    106.0 * k + lift * 2.0
}

fn pad(b: &mut Build, w: f32, h: f32) -> [f32; 4] {
    let k = b.k;
    let view = vault::view();
    b.scene.quads.push(Quad { rect: [0.0, 0.0, w, h], fill: [0.02, 0.03, 0.05, 0.5], ..Default::default() });
    let (pw, ph) = (400.0 * k, 236.0 * k);
    let (x, y) = (((w - pw) / 2.0).round(), ((h - ph) * 0.42).round());
    let mid = x + pw / 2.0;
    b.scene.quads.push(Quad { rect: [x + 10.0 * k, y + 22.0 * k, pw - 20.0 * k, ph - 10.0 * k], fill: [0.0, 0.0, 0.0, 0.62], radius: 22.0 * k, soft: 36.0 * k, ..Default::default() });
    b.scene.quads.push(Quad { rect: [x, y, pw, ph], fill: tone(RAISED, 0.99), line: white(0.12), radius: 22.0 * k, border: 1.0, ..Default::default() });
    b.scene.labels.push(Label { text: view.title, x: mid, y: y + 46.0 * k, size: 20.0 * k, color: INK, width: pw - 40.0 * k, bold: true, side: 3, ..Default::default() });
    b.scene.labels.push(Label { text: view.line, x: mid, y: y + 78.0 * k, size: 12.5 * k, color: DIM, width: pw - 36.0 * k, side: 3, ..Default::default() });
    let gap = 30.0 * k;
    let start = mid - (view.dots as f32 - 1.0) * gap / 2.0;
    for i in 0..view.dots {
        let dot = [start + i as f32 * gap - 7.0 * k, y + 118.0 * k, 14.0 * k, 14.0 * k];
        if i < view.filled {
            b.scene.quads.push(Quad { rect: dot, fill: tone(warm(), 1.0), radius: 7.0 * k, ..Default::default() });
        } else {
            b.scene.quads.push(Quad { rect: dot, line: white(0.36), radius: 7.0 * k, border: 1.5, ..Default::default() });
        }
    }
    b.scene.labels.push(Label { text: view.note, x: mid, y: y + 166.0 * k, size: 12.5 * k, color: [255, 142, 132, 255], width: pw - 40.0 * k, side: 3, ..Default::default() });
    b.scene.labels.push(Label { text: "Type the digits, then press Enter. Esc cancels.".to_string(), x: mid, y: y + 204.0 * k, size: 11.5 * k, color: FAINT, width: pw - 40.0 * k, side: 3, ..Default::default() });
    [x, y, pw, ph]
}

fn limits(b: &mut Build, w: f32, h: f32) -> [f32; 4] {
    let k = b.k;
    let top = strip::top(k) as f32;
    let mut tabs = shell::awake();
    let pw = 372.0 * k;
    let fixed = (52.0 + 122.0 + 10.0 + 122.0 + 10.0 + 106.0 + 44.0 + 16.0) * k;
    let room = ((h - top - 20.0 * k - fixed) / (36.0 * k)).floor().max(1.0) as usize;
    tabs.truncate(room);
    let ph = fixed + tabs.len().max(1) as f32 * 36.0 * k;
    let stage = shell::stage();
    let (x, y) = match strip::side() {
        strip::Side::Right => (stage[0] + stage[2] - 12.0 * k - pw - crate::overlay::rail_gap(k), (h - ph - 14.0 * k).max(top + 6.0 * k)),
        strip::Side::Left => (stage[0] + 12.0 * k + crate::overlay::rail_gap(k), (h - ph - 14.0 * k).max(top + 6.0 * k)),
        strip::Side::Row => (w - 14.0 * k - pw, top + 6.0 * k),
    };
    b.scene.quads.push(Quad { rect: [x + 8.0 * k, y + 20.0 * k, pw - 16.0 * k, ph - 10.0 * k], fill: [0.0, 0.0, 0.0, 0.62], radius: 20.0 * k, soft: 34.0 * k, ..Default::default() });
    b.scene.quads.push(Quad { rect: [x, y, pw, ph], fill: tone(RAISED, 0.99), line: white(0.12), radius: 20.0 * k, border: 1.0, ..Default::default() });
    b.text("Limits", x + 20.0 * k, y + 30.0 * k, 17.0 * k, INK, 200.0 * k, true);
    let (cx, cw) = (x + 20.0 * k, pw - 40.0 * k);
    let mut cy = y + 52.0 * k;
    cy += memory_block(b, cx, cy, cw, false) + 10.0 * k;
    cy += cpu_block(b, cx, cy, cw, false) + 10.0 * k;
    cy += net_block(b, cx, cy, cw, false) + 18.0 * k;
    b.text("Awake tabs in the background", cx + 4.0 * k, cy + 6.0 * k, 12.0 * k, FAINT, cw, false);
    let mut ry = cy + 26.0 * k;
    if tabs.is_empty() {
        b.text("Every other tab is asleep.", cx + 4.0 * k, ry + 14.0 * k, 12.5 * k, DIM, cw, false);
    }
    for (id, title, host, icon) in tabs {
        let s = (18.0 * k).round();
        if icon != 0 && paint::has_icon(icon) {
            b.scene.pictures.push(Picture { key: icon, rect: [(cx + 2.0 * k).round(), (ry + 17.0 * k - s / 2.0).round(), s, s], slot: 0, side: 0, ..Default::default() });
        } else {
            b.text(&host.chars().next().unwrap_or('?').to_uppercase().to_string(), cx + 6.0 * k, ry + 17.0 * k, 12.0 * k, DIM, 20.0 * k, true);
        }
        b.text(&title, cx + 30.0 * k, ry + 17.0 * k, 12.5 * k, INK, cw - 110.0 * k, false);
        let button = [cx + cw - 58.0 * k, ry + 4.0 * k, 58.0 * k, 26.0 * k];
        let hot = b.zone(button, Act::Sleep(id));
        b.scene.quads.push(Quad { rect: button, fill: if hot { tone(warm(), 0.22) } else { white(0.0) }, line: if hot { tone(warm(), 0.5) } else { white(0.14) }, radius: 9.0 * k, border: 1.0, ..Default::default() });
        b.text("Sleep", button[0] + 13.0 * k, ry + 17.0 * k, 11.5 * k, INK, 50.0 * k, false);
        ry += 36.0 * k;
    }
    [x, y, pw, ph]
}

fn settings(b: &mut Build, w: f32, h: f32, section: usize, scroll: f32, capture: Option<usize>) -> ([f32; 4], f32) {
    let k = b.k;
    let sheet = shell::stage();
    let _ = h;
    let (floor, ceil) = (sheet[1] + sheet[3], sheet[1]);
    b.scene.quads.push(Quad { rect: [-4.0, sheet[1], w + 8.0, sheet[3]], fill: [0.02, 0.03, 0.05, 0.3], ..Default::default() });
    b.zone(sheet, Act::Stay);
    let library = section >= 9;
    let shown: Vec<usize> = if library { vec![9, 10] } else { (0..9).collect() };
    let big = (sheet[2] * 0.037).clamp(28.0 * k, 50.0 * k).min((sheet[3] - 190.0 * k) / (9.0 * 1.1)).max(20.0 * k).round();
    let nx = sheet[0] + (46.0 * k).round();
    let mark = (34.0 * k).round();
    b.scene.pictures.push(Picture { key: strip::MARK, rect: [nx - (3.0 * k).round(), sheet[1] + (38.0 * k).round(), mark, mark], ..Default::default() });
    b.text(if library { "Library" } else { "Settings" }, nx + 42.0 * k, sheet[1] + 55.0 * k, 13.0 * k, strip::HAZE, 200.0 * k, true);
    let mut ny = sheet[1] + (98.0 * k).round() + big / 2.0;
    for &i in &shown {
        let name = SECTIONS[i];
        let rect = [nx - 22.0 * k, ny - big * 0.55, big * 5.6, big * 1.1];
        let hot = b.zone(rect, Act::Section(i));
        let on = i == section;
        let mut color = INK;
        color[3] = if on { 255 } else if hot { 184 } else { 107 };
        if on {
            color = ink(warm());
            let reach = (SPANS[i] - 0.6).max(0.0);
            let dabs = (reach / 0.42).ceil().max(1.0);
            for n in 0..=dabs as usize {
                b.scene.labels.push(Label { text: "_".to_string(), x: nx + reach * big * n as f32 / dabs, y: ny + big * 0.09, size: big, color, width: big, face: 1, ..Default::default() });
            }
        }
        b.scene.labels.push(Label { text: name.to_string(), x: nx, y: ny, size: big, color, width: big * 6.4, face: 1, ..Default::default() });
        ny += (big * 1.1).round();
    }
    b.text(if library { "Ctrl H and Ctrl J open these." } else { "Saved as you go." }, nx, ny + 16.0 * k, 12.0 * k, strip::HAZE, 240.0 * k, false);

    let cx = (sheet[0] + (sheet[2] * 0.3).max(220.0 * k) + 24.0 * k).round();
    let cw = (sheet[0] + sheet[2] - cx - 60.0 * k).min(708.0 * k).round();
    let right = cx + cw - 22.0 * k;
    let gap = (16.0 * k).round();
    let row = (64.0 * k).round();
    let first = b.zones.len();
    let mut y = sheet[1] + (44.0 * k).round() - scroll;
    match section {
        0 => {
            let now = store::setting("theme").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "Dusk".to_string());
            let hh = (229.0 * k).round();
            let top = b.sheet_card(cx, y, cw, hh, "Theme", "A fog colour and the light that goes with it.");
            let step = ((cw - 44.0 * k) / 7.0).min(90.0 * k).floor();
            for (i, theme) in THEMES.iter().enumerate() {
                let vial = [cx + 22.0 * k + i as f32 * step, top + 12.0 * k, step - (10.0 * k).round(), (108.0 * k).round()];
                let on = theme.0.eq_ignore_ascii_case(&now);
                let hot = b.zone([vial[0], vial[1], vial[2], vial[3] + 30.0 * k], Act::Theme(i));
                let deep = paint::hsl(theme.1, theme.3[0], theme.3[1]);
                let fog = paint::hsl(theme.1, theme.2[0], theme.2[1]);
                let lift = if on { -(8.0 * k).round() } else if hot { -(5.0 * k).round() } else { 0.0 };
                b.scene.quads.push(Quad { rect: [vial[0], vial[1] + lift, vial[2], vial[3]], fill: tone(deep, 1.0), line: if on { tone(theme.4, 0.95) } else { white(0.1) }, radius: (18.0 * k).round(), border: if on { 1.5 } else { 1.0 }, ..Default::default() });
                b.scene.quads.push(Quad { rect: [vial[0] + 6.0 * k, vial[1] + lift + vial[3] * 0.5, vial[2] - 12.0 * k, vial[3] * 0.5 - 6.0 * k], fill: tone(fog, 0.55), radius: 14.0 * k, soft: 10.0 * k, ..Default::default() });
                b.scene.quads.push(Quad { rect: [vial[0] + vial[2] / 2.0 - 9.0 * k, vial[1] + lift + 18.0 * k, 18.0 * k, 18.0 * k], fill: tone(theme.4, 0.95), radius: 9.0 * k, soft: 5.0 * k, ..Default::default() });
                b.text(theme.0, vial[0] + 4.0 * k, vial[1] + vial[3] + 20.0 * k, 12.5 * k, if on { INK } else { strip::HAZE }, step, on);
            }
            y += hh + gap;
            let hh = (49.0 * k).round() + row * 2.0 + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Colour and mist", "");
            b.field(cx, top, cw, "Accent", "The light on the active tab, switches and sliders");
            let chosen = store::setting("accent").and_then(|v| v.as_str().map(str::to_lowercase));
            for (i, hex) in ACCENTS.iter().enumerate() {
                let Some(color) = paint::hex(hex) else {
                    continue;
                };
                let dot = (22.0 * k).round();
                let (sx, sy) = ((right - (ACCENTS.len() - i) as f32 * (dot + (10.0 * k).round()) + (10.0 * k).round()).round(), (top + (row - dot) / 2.0).round());
                let hot = b.zone([sx - 5.0 * k, sy - 5.0 * k, dot + 10.0 * k, dot + 10.0 * k], Act::Accent(i));
                if chosen.as_deref() == Some(*hex) {
                    let grow = (4.0 * k).round();
                    b.scene.quads.push(Quad { rect: [sx - grow, sy - grow, dot + grow * 2.0, dot + grow * 2.0], line: tone(color, 1.0), radius: dot / 2.0 + grow, border: 1.5, ..Default::default() });
                }
                let swell = if hot { (2.0 * k).round() } else { 0.0 };
                b.scene.quads.push(Quad { rect: [sx - swell, sy - swell, dot + swell * 2.0, dot + swell * 2.0], fill: tone(color, 1.0), radius: dot / 2.0 + swell, ..Default::default() });
            }
            b.field(cx, top + row, cw, "Mist", "How much fog there is");
            let mist = paint::mist();
            b.slide(right - 300.0 * k, top + row + 17.0 * k, 230.0 * k, mist / 1.5, Act::Mist);
            b.mono(&format!("{:.0}%", mist * 100.0), right, top + row + 32.0 * k, 12.0 * k, strip::HAZE);
            y += hh + gap;
            let hh = (49.0 * k).round() + row * 4.0 + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Motion", "");
            b.field(cx, top, cw, "Animations", "Calm is slower, Quick is snappier");
            let pace = (store::setting("pace").and_then(|v| v.as_f64()).unwrap_or(1.0) * 100.0).round() as u32;
            let options: Vec<(&str, bool, Act)> = [("Calm", 150), ("Normal", 100), ("Quick", 60)].iter().map(|(n, p)| (*n, *p == pace, Act::Pace(*p))).collect();
            b.seg(right, top + 12.0 * k, &options);
            b.field(cx, top + row, cw, "Workspace switch", "What you see when you move to another workspace");
            let fog = store::setting("ws_fog").and_then(|v| v.as_bool()).unwrap_or(true);
            b.seg(right, top + row + 12.0 * k, &[("Fog", fog, Act::Fog(true)), ("Instant", !fog, Act::Fog(false))]);
            b.field(cx, top + row * 2.0, cw, "Opening", "Nisli rises out of the mist when it starts. A click skips it.");
            b.toggle(right - 36.0 * k, top + row * 2.0 + 21.0 * k, flag("intro", true), Act::Flag("intro", true), 1.0);
            b.field(cx, top + row * 3.0, cw, "Ready tabs at start", "Loads the tabs next to the one you left on, so they open instantly");
            let ready = store::setting("preload").and_then(|v| v.as_u64()).unwrap_or(4);
            let options: Vec<(&str, bool, Act)> = [("None", 0u64), ("4", 4), ("8", 8), ("All", 99)].iter().map(|(n, v)| (*n, *v == ready, Act::Preload(*v))).collect();
            b.seg(right, top + row * 3.0 + 12.0 * k, &options);
            y += hh + gap;
            let allowed = shell::notify_sites();
            let lines = if allowed.is_empty() { 2.0 } else { 3.0 };
            let hh = (49.0 * k).round() + row * lines + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Sites", "");
            b.field(cx, top, cw, "Block ads and trackers", "Stops them before they load");
            b.toggle(right - 36.0 * k, top + 21.0 * k, block::enabled(), Act::Shield, 1.0);
            b.field(cx, top + row, cw, "Site notifications", "A site asks once, then can notify you while Nisli is open");
            b.toggle(right - 36.0 * k, top + row + 21.0 * k, flag("notify", true), Act::Flag("notify", true), 1.0);
            if !allowed.is_empty() {
                let mut names = allowed.iter().take(4).cloned().collect::<Vec<_>>().join(", ");
                if allowed.len() > 4 {
                    names.push_str(&format!(" and {} more", allowed.len() - 4));
                }
                b.field(cx, top + row * 2.0, cw, "Allowed to notify", &names);
                let pw = b.pill_w("", "Forget all");
                b.pill(right - pw, top + row * 2.0 + 15.0 * k, "", "Forget all", Act::NotifyReset);
            }
            y += hh + gap;
            let hh = (49.0 * k).round() + row * 3.0 + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Screen", "");
            let near = store::setting("mist_fps").and_then(|v| v.as_u64()).unwrap_or(30);
            let far = store::setting("mist_away").and_then(|v| v.as_u64()).unwrap_or(0);
            b.field(cx, top, cw, "Mist while you use Nisli", "How smoothly it drifts");
            let options: Vec<(&str, bool, Act)> = [("60 fps", 60), ("30 fps", 30)].iter().map(|(n, f)| (*n, *f == near, Act::Tempo("mist_fps", *f))).collect();
            b.seg(right, top + 12.0 * k, &options);
            b.field(cx, top + row, cw, "Mist while another app is in front", "Frozen costs nothing");
            let options: Vec<(&str, bool, Act)> = [("60 fps", 60), ("30 fps", 30), ("Frozen", 0)].iter().map(|(n, f)| (*n, *f == far, Act::Tempo("mist_away", *f))).collect();
            b.seg(right, top + row + 12.0 * k, &options);
            b.field(cx, top + row * 2.0, cw, "Standard colours", "Try it if pages look too strong. Needs a restart");
            b.toggle(right - 36.0 * k, top + row * 2.0 + 21.0 * k, flag("plain_color", false), Act::Flag("plain_color", false), 1.0);
            y += hh;
        }
        1 => {
            let hh = (71.0 + 84.0 + 12.0 + 26.0 + 18.0) * k;
            let top = b.sheet_card(cx, y, cw, hh, "Rail", "Where workspaces, bookmarks and tools sit.");
            let now = strip::side();
            let tiles: [(u8, &'static str, &str, bool); 3] =
                [(0, "right", "On the right", now == strip::Side::Right), (1, "left", "On the left", now == strip::Side::Left), (2, "row", "Third row", now == strip::Side::Row)];
            for (i, (kind, id, name, on)) in tiles.into_iter().enumerate() {
                let tile = [(cx + 14.0 * k + i as f32 * 160.0 * k).round(), (top + 4.0 * k).round(), (152.0 * k).round(), (126.0 * k).round()];
                let hot = b.zone(tile, Act::Rail(id));
                if on || hot {
                    b.scene.quads.push(Quad { rect: tile, fill: white(if on { 0.12 } else { 0.06 }), radius: (17.0 * k).round(), ..Default::default() });
                }
                let art = [tile[0] + (8.0 * k).round(), tile[1] + (8.0 * k).round(), (136.0 * k).round(), (84.0 * k).round()];
                b.mock(art, kind, on);
                b.text(name, tile[0] + 11.0 * k, tile[1] + 108.0 * k, 12.5 * k, if on { INK } else { strip::SOFT }, 140.0 * k, on);
            }
            y += hh + gap;
            let hidden = store::hidden_tiles();
            let lines = if hidden.is_empty() { 3.0 } else { 4.0 };
            let hh = (71.0 * k).round() + row * lines + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "New tab page", "Right-click a tile there to move or hide it. Tiles follow the order of your bookmarks.");
            b.field(cx, top, cw, "Shortcut tiles", "Your first bookmarks as big icons");
            b.toggle(right - 36.0 * k, top + 21.0 * k, flag("home_tiles", true), Act::Flag("home_tiles", true), 1.0);
            b.field(cx, top + row, cw, "How many tiles", "");
            let count = store::setting("home_count").and_then(|v| v.as_u64()).unwrap_or(8);
            let options: Vec<(&str, bool, Act)> = [("4", 4), ("8", 8), ("12", 12), ("16", 16)].iter().map(|(n, c)| (*n, *c == count, Act::HomeCount(*c))).collect();
            b.seg(right, top + row + 12.0 * k, &options);
            b.field(cx, top + row * 2.0, cw, "Stats line", "Sleeping tabs, memory given back and trackers stopped");
            b.toggle(right - 36.0 * k, top + row * 2.0 + 21.0 * k, flag("home_stats", true), Act::Flag("home_stats", true), 1.0);
            if !hidden.is_empty() {
                let names: Vec<String> = hidden.iter().take(4).map(|u| store::host(u)).collect();
                b.field(cx, top + row * 3.0, cw, &format!("{} hidden {}", hidden.len(), if hidden.len() == 1 { "tile" } else { "tiles" }), &names.join(", "));
                let pw = b.pill_w("", "Show all");
                b.pill(right - pw, top + row * 3.0 + 15.0 * k, "", "Show all", Act::HomeShow);
            }
            y += hh + gap;
            let hh = (71.0 * k).round() + row * 2.0 + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Sleep", "Sleeping tabs give their memory back and wake when you click them.");
            b.field(cx, top, cw, "Put a tab to sleep after", "");
            let now = store::setting("sleep_minutes").and_then(|v| v.as_u64()).unwrap_or(30);
            let options: Vec<(&str, bool, Act)> =
                [("1 min", 1), ("5 min", 5), ("15 min", 15), ("30 min", 30), ("1 hour", 60)].iter().map(|(n, m)| (*n, *m == now, Act::SleepAfter(*m))).collect();
            b.seg(right, top + 12.0 * k, &options);
            b.field(cx, top + row, cw, "Put a workspace to sleep after", "");
            let now = store::setting("space_minutes").and_then(|v| v.as_u64()).unwrap_or(30);
            let options: Vec<(&str, bool, Act)> =
                [("5 min", 5), ("10 min", 10), ("30 min", 30), ("1 hour", 60), ("Never", 0)].iter().map(|(n, m)| (*n, *m == now, Act::SpaceAfter(*m))).collect();
            b.seg(right, top + row + 12.0 * k, &options);
            y += hh + gap;
            let hh = (49.0 * k).round() + row + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Startup", "");
            b.field(cx, top, cw, "Reopen your tabs", "Off starts every launch on a fresh new tab page");
            b.toggle(right - 36.0 * k, top + 21.0 * k, flag("restore", true), Act::Flag("restore", true), 1.0);
            y += hh;
        }
        2 => {
            let spaces = shell::space_briefs();
            let line = (66.0 * k).round();
            let hh = (71.0 * k).round() + spaces.len() as f32 * line + 58.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Workspaces", "Each one keeps its own tabs and tints the fog. Right-click one anywhere for the same options.");
            let last = spaces.len().saturating_sub(1);
            for (i, (name, icon, tilt, tabs, asleep, live)) in spaces.iter().enumerate() {
                let ry = top + i as f32 * line;
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                let side = (36.0 * k).round();
                strip::chip(&mut b.scene, *tilt, icon, [(cx + 22.0 * k).round(), (ry + (line - side) / 2.0).round(), side, side], *live, k);
                b.text(name, cx + 72.0 * k, ry + 24.0 * k, 14.0 * k, INK, cw * 0.5, true);
                let mut note = format!("{} {}", tabs, if *tabs == 1 { "tab" } else { "tabs" });
                if *asleep > 0 {
                    note.push_str(&format!(", {asleep} asleep"));
                }
                if *live {
                    note.push_str(", open now");
                }
                b.text(&note, cx + 72.0 * k, ry + 44.0 * k, 12.0 * k, strip::HAZE, cw * 0.5, false);
                let btn = (32.0 * k).round();
                let step = btn + (2.0 * k).round();
                let by = (ry + (line - btn) / 2.0).round();
                let x0 = right - step * 4.0 + (2.0 * k).round();
                b.tool([x0, by, btn, btn], "pencil", Act::SpaceEdit(i), true, false);
                b.tool([x0 + step, by, btn, btn], "arrow-up", Act::SpaceMove(i, -1), i > 0, false);
                b.tool([x0 + step * 2.0, by, btn, btn], "arrow-down", Act::SpaceMove(i, 1), i < last, false);
                b.tool([x0 + step * 3.0, by, btn, btn], "trash-2", Act::SpaceDrop(i), last > 0, true);
            }
            b.pill(cx + 22.0 * k, top + spaces.len() as f32 * line + 6.0 * k, "plus", "New workspace", Act::SpaceNew);
            y += hh;
        }
        3 => {
            let bw = cw;
            b.text("Drag a bar to set a ceiling. A hard limit holds even when nothing else needs the room.", cx + 2.0 * k, y + 10.0 * k, 12.5 * k, strip::HAZE, cw, false);
            y += 34.0 * k;
            y += memory_block(b, cx, y, bw, true) + 14.0 * k;
            y += cpu_block(b, cx, y, bw, true) + 14.0 * k;
            y += net_block(b, cx, y, bw, true);
        }
        4 => {
            let line = (38.0 * k).round();
            let hh = (71.0 * k).round() + cmd::ACTIONS.len() as f32 * line + 10.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Shortcuts", "Click a shortcut, then press the new keys. Backspace clears it, Esc cancels.");
            for (i, action) in cmd::ACTIONS.iter().enumerate() {
                let ry = top + i as f32 * line;
                if ry + line < ceil || ry > floor {
                    continue;
                }
                let on = cmd::enabled(action.id);
                let waiting = capture == Some(i);
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                b.text(action.name, cx + 22.0 * k, ry + 19.0 * k, 13.5 * k, if on { INK } else { strip::HAZE }, cw - 300.0 * k, false);
                let combo = cmd::bound(action.id);
                let label = if waiting {
                    if matches!(action.id, "ws" | "tab") { "Press keys with a number".to_string() } else { "Press keys".to_string() }
                } else if combo.is_empty() {
                    "None".to_string()
                } else {
                    cmd::show(&combo)
                };
                let kw = (label.chars().count() as f32 * 7.2 * k + 24.0 * k).max(78.0 * k).round();
                let chip = [right - 46.0 * k - kw, ry + 6.0 * k, kw, 27.0 * k];
                let hot = b.zone(chip, Act::Rebind(i));
                b.scene.quads.push(Quad { rect: chip, fill: white(if hot || waiting { 0.14 } else { 0.08 }), line: if waiting { tone(warm(), 0.9) } else { white(0.0) }, radius: 8.0 * k, border: 1.5, ..Default::default() });
                b.scene.labels.push(Label { text: label, x: chip[0] + kw / 2.0, y: ry + 19.5 * k, size: 11.5 * k, color: if waiting { ink(warm()) } else if on { DIM } else { strip::HAZE }, width: kw, face: 2, side: 3, ..Default::default() });
                b.toggle(right - 30.0 * k, ry + 11.0 * k, on, Act::KeyOn(i), 0.78);
            }
            y += hh + gap;
            b.pill(cx, y, "rotate-cw", "Reset every shortcut", Act::ResetKeys);
            y += 34.0 * k;
        }
        6 => {
            let has = vault::exists();
            let hh = (71.0 * k).round() + row * 2.0 + 6.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Vault", "Passwords are locked with your PIN and never leave this computer.");
            b.field(cx, top, cw, "PIN", if has { "Asked every time a password is used" } else { "Not set yet. Pick one now or when you save your first password" });
            let label = if has { "Change PIN" } else { "Set a PIN" };
            let pw = b.pill_w("key-round", label);
            b.pill(right - pw, top + 15.0 * k, "key-round", label, Act::SetPin);
            b.field(cx, top + row, cw, "Offer to save passwords", "A prompt shows up after you type one into a sign-in page");
            b.toggle(right - 36.0 * k, top + row + 21.0 * k, vault::offers(), Act::Flag("offer_pass", true), 1.0);
            y += hh + gap;
            let hosts = vault::hosts();
            let line = (40.0 * k).round();
            let hh = (71.0 * k).round() + if hosts.is_empty() { 74.0 * k } else { hosts.len() as f32 * line + 10.0 * k };
            let top = b.sheet_card(cx, y, cw, hh, "Saved passwords", &format!("{} fills the one for the page you are on. {} saves by hand.", cmd::keys("fill"), cmd::keys("savepass")));
            if hosts.is_empty() {
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, top.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                b.text("Nothing saved yet.", cx + 22.0 * k, top + 26.0 * k, 14.0 * k, INK, cw, true);
                b.text("Sign in somewhere and Nisli offers to keep the password. Data imports the ones you already have.", cx + 22.0 * k, top + 50.0 * k, 12.5 * k, strip::HAZE, cw - 44.0 * k, false);
            }
            for (i, host) in hosts.iter().enumerate() {
                let ry = top + i as f32 * line;
                if ry + line < ceil || ry > floor {
                    continue;
                }
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                let key = store::host_key(host);
                store::load_icon(key);
                strip::site(&mut b.scene, key, host, cx + 32.0 * k, ry + line / 2.0, 16.0 * k, 0);
                b.text(host, cx + 54.0 * k, ry + 20.0 * k, 13.5 * k, INK, cw - 190.0 * k, false);
                let button = [right - 78.0 * k, ry + 6.0 * k, 78.0 * k, 28.0 * k];
                let hot = b.zone(button, Act::Forget(i));
                b.scene.quads.push(Quad { rect: button, fill: if hot { [0.86, 0.22, 0.28, 0.3] } else { white(0.08) }, radius: 9.0 * k, ..Default::default() });
                b.scene.labels.push(Label { text: "Remove".to_string(), x: button[0] + button[2] / 2.0, y: ry + 20.0 * k, size: 11.5 * k, color: INK, width: button[2], side: 3, ..Default::default() });
            }
            y += hh;
        }
        7 => {
            let marks = store::marks();
            let form = form_of(|w| matches!(w, What::Mark(_)));
            let line = (46.0 * k).round();
            let head = if form.is_some() { (142.0 * k).round() } else { (50.0 * k).round() };
            let hh = (71.0 * k).round() + head + marks.len().max(1) as f32 * line + 10.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Bookmarks", "They sit in the rail and become the tiles on the new tab page. The order here is the order everywhere.");
            match &form {
                Some(form) => b.form(cx, top + 4.0 * k, cw, form),
                None => {
                    b.pill(cx + 22.0 * k, top + 4.0 * k, "plus", "Add a bookmark", Act::FormOpen(What::Mark(None)));
                }
            }
            let editing = form.as_ref().and_then(|f| mark_of(f, &marks));
            let list = top + head;
            if marks.is_empty() {
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, list.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                b.text("No bookmarks yet. Press the star in the address bar on any page.", cx + 22.0 * k, list + line / 2.0, 12.5 * k, strip::HAZE, cw - 44.0 * k, false);
            }
            let last = marks.len().saturating_sub(1);
            for (i, mark) in marks.iter().enumerate() {
                let ry = list + i as f32 * line;
                if ry + line < ceil || ry > floor {
                    continue;
                }
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                if editing == Some(i) {
                    b.scene.quads.push(Quad { rect: [cx + 12.0 * k, ry + 3.0 * k, cw - 24.0 * k, line - 5.0 * k], fill: tone(warm(), 0.08), radius: (10.0 * k).round(), ..Default::default() });
                }
                let folder = mark.url.is_empty();
                let host = store::host(&mark.url);
                if folder {
                    strip::ico(&mut b.scene, "folder", cx + 33.0 * k, ry + line / 2.0, 16.0 * k, strip::SOFT, 0, 0);
                } else {
                    let key = store::host_key(&host);
                    store::load_icon(key);
                    strip::site(&mut b.scene, key, &host, cx + 33.0 * k, ry + line / 2.0, 20.0 * k, 0);
                }
                let room = cw - 230.0 * k;
                b.text(&store::label(mark), cx + 56.0 * k, ry + 15.0 * k, 13.5 * k, INK, room, false);
                let note = if folder { format!("{} inside", mark.kids.len()) } else { host };
                b.text(&note, cx + 56.0 * k, ry + 32.0 * k, 11.5 * k, strip::HAZE, room, false);
                let btn = (32.0 * k).round();
                let step = btn + (2.0 * k).round();
                let by = (ry + (line - btn) / 2.0).round();
                let x0 = right - step * 4.0 + (2.0 * k).round();
                b.tool([x0, by, btn, btn], "pencil", Act::FormOpen(What::Mark(Some(i))), true, false);
                b.tool([x0 + step, by, btn, btn], "arrow-up", Act::MarkMove(i, -1), i > 0, false);
                b.tool([x0 + step * 2.0, by, btn, btn], "arrow-down", Act::MarkMove(i, 1), i < last, false);
                b.tool([x0 + step * 3.0, by, btn, btn], "trash-2", Act::MarkDrop(i), true, true);
            }
            y += hh;
        }
        8 => {
            let found = crate::data::found();
            let space = (8.0 * k).round();
            let tall = (34.0 * k).round();
            let wrap = |b: &mut Build, items: &[(&str, String, Act)], top: f32| -> f32 {
                let (mut px, mut py) = (cx + 22.0 * k, top);
                for (icon, label, act) in items {
                    let w = b.pill_w(icon, label);
                    if px + w > cx + cw - 22.0 * k && px > cx + 22.0 * k {
                        px = cx + 22.0 * k;
                        py += tall + space;
                    }
                    b.pill(px, py, icon, label, act.clone());
                    px += w + space;
                }
                py + tall - top
            };
            let lines = |b: &Build, items: &[(&str, String, Act)]| -> f32 {
                let (mut px, mut n) = (0.0, 1.0);
                for (icon, label, _) in items {
                    let w = b.pill_w(icon, label);
                    if px + w > cw - 44.0 * k && px > 0.0 {
                        px = 0.0;
                        n += 1.0;
                    }
                    px += w + space;
                }
                n * tall + (n - 1.0) * space
            };
            let total = crate::data::marks_total();
            let mut items: Vec<(&str, String, Act)> = found.iter().enumerate().filter(|(_, f)| f.1).map(|(i, f)| ("download", format!("From {}", f.0), Act::Data(0, i))).collect();
            items.push(("download", "From a file".to_string(), Act::Data(1, 0)));
            items.push(("upload", "Export".to_string(), Act::Data(2, 0)));
            let hh = (71.0 * k).round() + lines(b, &items) + 50.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Bookmarks", &format!("{total} saved. Importing only adds what is missing."));
            let used = wrap(b, &items, top + 6.0 * k);
            b.text("Export writes one HTML file that every browser can read.", cx + 22.0 * k, top + used + 26.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            y += hh + gap;
            let items: Vec<(&str, String, Act)> = crate::data::history_sources().into_iter().map(|(i, name)| ("download", format!("From {name}"), Act::Data(9, i))).collect();
            if !items.is_empty() {
                let hh = (71.0 * k).round() + lines(b, &items) + 50.0 * k;
                let top = b.sheet_card(cx, y, cw, hh, "History", "Pages you visited elsewhere, so search and the address bar know them.");
                let used = wrap(b, &items, top + 6.0 * k);
                b.text("Close the other browser first. It locks its history while it runs.", cx + 22.0 * k, top + used + 26.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
                y += hh + gap;
            }
            let on = crate::rewind::enabled();
            let items: Vec<(&str, String, Act)> = vec![("history", if on { "Turn off".to_string() } else { "Turn on".to_string() }, Act::Data(10, 0)), ("trash-2", "Forget everything".to_string(), Act::Data(11, 0))];
            let hh = (71.0 * k).round() + lines(b, &items) + 68.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Rewind", &format!("{}. {} pages remembered.", if on { "On" } else { "Off" }, crate::rewind::count()));
            let used = wrap(b, &items, top + 6.0 * k);
            b.text("Type a few words you remember from any page you read and the address bar finds it.", cx + 22.0 * k, top + used + 26.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            b.text("Saved only on this computer. Skips private windows, password pages, mail and banks.", cx + 22.0 * k, top + used + 45.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            y += hh + gap;
            let saved = vault::hosts().len();
            let items: Vec<(&str, String, Act)> = vec![("download", "Import a CSV".to_string(), Act::Data(3, 0)), ("upload", "Export a CSV".to_string(), Act::Data(4, 0))];
            let hh = (71.0 * k).round() + lines(b, &items) + 68.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Passwords", &format!("{saved} in the vault. Both ways ask for your PIN."));
            let used = wrap(b, &items, top + 6.0 * k);
            b.text("Other browsers keep passwords locked. Export a CSV there, then import it here.", cx + 22.0 * k, top + used + 26.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            b.text("An exported CSV is plain text. Delete it once you are done.", cx + 22.0 * k, top + used + 45.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            y += hh + gap;
            let live = crate::exts::live().len();
            let mut items: Vec<(&str, String, Act)> = found.iter().enumerate().filter(|(_, f)| f.2).map(|(i, f)| ("download", format!("From {}", f.0), Act::Data(7, i))).collect();
            items.push(("download", "From a list".to_string(), Act::Data(6, 0)));
            items.push(("upload", "Export the list".to_string(), Act::Data(5, 0)));
            let hh = (71.0 * k).round() + lines(b, &items) + 50.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Extensions", &format!("{live} installed. The list holds names and store links, not the extensions themselves."));
            let used = wrap(b, &items, top + 6.0 * k);
            b.text("Each one has to be added by hand, so importing opens the store pages as sleeping tabs.", cx + 22.0 * k, top + used + 26.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            y += hh + gap;
            let feed = crate::update::feed();
            let items: Vec<(&str, String, Act)> = vec![("rotate-cw", "Check now".to_string(), Act::Data(8, 0))];
            let hh = (71.0 * k).round() + lines(b, &items) + 50.0 * k;
            let note = if feed.is_empty() { format!("Version {}. No update source is set yet.", env!("CARGO_PKG_VERSION")) } else { format!("Version {}. Checked every few hours, installed when you restart.", env!("CARGO_PKG_VERSION")) };
            let top = b.sheet_card(cx, y, cw, hh, "Updates", &note);
            let used = wrap(b, &items, top + 6.0 * k);
            let line = if feed.is_empty() { "Set update_feed in settings.json to a release feed to turn this on.".to_string() } else { format!("Source: {}", store::host(&feed)) };
            b.text(&line, cx + 22.0 * k, top + used + 26.0 * k, 12.0 * k, strip::HAZE, cw - 44.0 * k, false);
            y += hh;
        }
        9 => {
            let query = QUERY.with(|q| q.borrow().clone());
            let site = SITE.with(|s| s.borrow().clone());
            let range = RANGE.get();
            let today = crate::downloads::day_of(store::now());
            let (from, to) = match range {
                1 => (crate::downloads::day_start(today), u64::MAX),
                2 => (crate::downloads::day_start(today - 1), crate::downloads::day_start(today)),
                3 => (crate::downloads::day_start(today - 6), u64::MAX),
                4 => (crate::downloads::day_start(today - 29), u64::MAX),
                _ => (0, u64::MAX),
            };
            let (rows, total) = store::history(&query, from, to, &site);
            let line = (46.0 * k).round();
            let dayh = (36.0 * k).round();
            let mut entries: Vec<Result<usize, (i64, usize)>> = Vec::new();
            let mut last_day = None;
            for (i, row) in rows.iter().take(800).enumerate() {
                let day = if row.when == 0 { i64::MIN } else { crate::downloads::day_of(row.when) };
                if last_day != Some(day) {
                    let n = rows[i..].iter().take_while(|r| (if r.when == 0 { i64::MIN } else { crate::downloads::day_of(r.when) }) == day).count();
                    entries.push(Err((day, n)));
                    last_day = Some(day);
                }
                entries.push(Ok(i));
            }
            let body: f32 = entries.iter().map(|e| if e.is_ok() { line } else { dayh }).sum::<f32>().max(line);
            let head = (104.0 * k).round();
            let hh = (71.0 * k).round() + head + body + 10.0 * k;
            let filtered = !query.trim().is_empty() || !site.is_empty() || range != 0;
            let note = if filtered {
                format!("{} visit{} shown from {total} pages.", rows.len(), if rows.len() == 1 { "" } else { "s" })
            } else {
                format!("{total} pages, {} visits. Type to search.", rows.len())
            };
            let top = b.sheet_card(cx, y, cw, hh, "History", &note);
            let label = if filtered { "Remove these" } else { "Clear all" };
            let clear_w = b.pill_w("trash-2", label);
            let field = [(cx + 22.0 * k).round(), (top + 2.0 * k).round(), (cw - 54.0 * k - clear_w).round(), (38.0 * k).round()];
            b.input(field, &query, "Search titles and addresses", true, Act::Stay);
            if !rows.is_empty() {
                b.pill(right - clear_w, top + 4.0 * k, "trash-2", label, if filtered { Act::HistDropShown } else { Act::HistClear });
            }
            let names = ["All", "Today", "Yesterday", "7 days", "30 days"];
            let options: Vec<(&str, bool, Act)> = names.iter().enumerate().map(|(i, n)| (*n, range as usize == i, Act::HistRange(i as u8))).collect();
            b.seg(right, top + 46.0 * k, &options);
            if !site.is_empty() {
                let short: String = if site.chars().count() > 18 { format!("{}…", site.chars().take(17).collect::<String>()) } else { site.clone() };
                b.pill(cx + 22.0 * k, top + 49.0 * k, "x", &short, Act::HistSite(String::new()));
            }
            let mut ry = top + head;
            if entries.is_empty() {
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                let empty = if filtered { "Nothing matches these filters." } else { "Nothing here yet. Pages show up after you visit them." };
                b.text(empty, cx + 22.0 * k, ry + line / 2.0, 12.5 * k, strip::HAZE, cw - 44.0 * k, false);
            }
            for entry in &entries {
                let tall = if entry.is_ok() { line } else { dayh };
                if ry + tall < ceil || ry > floor {
                    ry += tall;
                    continue;
                }
                match entry {
                    Err((day, n)) => {
                        let name = if *day == i64::MIN { "Earlier".to_string() } else { crate::downloads::day_name(*day) };
                        b.text(&name, cx + 22.0 * k, ry + 22.0 * k, 12.5 * k, strip::SOFT, cw - 160.0 * k, true);
                        b.mono(&format!("{n} visit{}", if *n == 1 { "" } else { "s" }), right, ry + 22.0 * k, 11.0 * k, strip::HAZE);
                    }
                    Ok(i) => {
                        let seen = &rows[*i];
                        b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                        let rect = [cx + 12.0 * k, ry + 3.0 * k, cw - 24.0 * k, line - 5.0 * k];
                        if b.zone(rect, Act::HistOpen(seen.url.clone())) {
                            b.scene.quads.push(Quad { rect, fill: white(0.05), radius: (10.0 * k).round(), ..Default::default() });
                        }
                        let host = store::host(&seen.url);
                        let key = store::host_key(&host);
                        store::load_icon(key);
                        let stamp = if seen.when > 0 { crate::downloads::clock(seen.when) } else { "--:--".to_string() };
                        b.mono(&stamp, cx + 66.0 * k, ry + line / 2.0, 11.5 * k, strip::HAZE);
                        strip::site(&mut b.scene, key, &host, cx + 88.0 * k, ry + line / 2.0, 20.0 * k, 0);
                        let room = cw - 230.0 * k;
                        let title = if seen.title.is_empty() { &seen.url } else { &seen.title };
                        b.text(title, cx + 110.0 * k, ry + 15.0 * k, 13.5 * k, INK, room, false);
                        let sub = if seen.count > 1 { format!("{host}  ·  {} visits in all", seen.count) } else { host.clone() };
                        b.text(&sub, cx + 110.0 * k, ry + 32.0 * k, 11.5 * k, strip::HAZE, room, false);
                        let btn = (32.0 * k).round();
                        let by = (ry + (line - btn) / 2.0).round();
                        let x1 = right - btn + (6.0 * k).round();
                        if site.is_empty() {
                            b.tool([x1 - btn - (2.0 * k).round(), by, btn, btn], "globe", Act::HistSite(host.clone()), true, false);
                        }
                        b.tool([x1, by, btn, btn], "x", Act::HistDrop(seen.url.clone()), true, true);
                    }
                }
                ry += tall;
            }
            y += hh;
        }
        10 => {
            let items = crate::downloads::list();
            let line = (60.0 * k).round();
            let head = (52.0 * k).round();
            let hh = (71.0 * k).round() + head + items.len().max(1) as f32 * line + 10.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Downloads", &format!("Files are saved to {}", crate::downloads::folder()));
            let w1 = b.pill(cx + 22.0 * k, top + 4.0 * k, "folder-open", "Open the folder", Act::DlFolder);
            if items.iter().any(|d| d.state != crate::downloads::GOING && d.state != crate::downloads::PAUSED) {
                b.pill(cx + 22.0 * k + w1 + 8.0 * k, top + 4.0 * k, "trash-2", "Clear the list", Act::DlClear);
            }
            let list = top + head;
            if items.is_empty() {
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, list.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                b.text("Nothing downloaded yet.", cx + 22.0 * k, list + line / 2.0, 12.5 * k, strip::HAZE, cw - 44.0 * k, false);
            }
            for (i, d) in items.iter().enumerate() {
                let ry = list + i as f32 * line;
                if ry + line < ceil || ry > floor {
                    continue;
                }
                use crate::downloads::{DONE, GOING, PAUSED, size};
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                let live = d.state == GOING || d.state == PAUSED;
                if d.state == DONE {
                    let rect = [cx + 12.0 * k, ry + 3.0 * k, cw - 24.0 * k, line - 5.0 * k];
                    if b.zone(rect, Act::DlOpen(i)) {
                        b.scene.quads.push(Quad { rect, fill: white(0.05), radius: (10.0 * k).round(), ..Default::default() });
                    }
                }
                strip::ico(&mut b.scene, if d.state == DONE { "file" } else { "download" }, cx + 33.0 * k, ry + line / 2.0, 18.0 * k, if d.state == DONE { strip::SOFT } else { strip::HAZE }, 0, 0);
                let room = cw - 220.0 * k;
                b.text(&d.name, cx + 56.0 * k, ry + 19.0 * k, 13.5 * k, if d.state == DONE || live { INK } else { strip::HAZE }, room, false);
                let total = if d.total > 0 { d.total } else { d.got };
                let note = match d.state {
                    GOING if d.total > 0 => format!("{} of {}  ·  {}/s", size(d.got), size(d.total), size(d.speed)),
                    GOING => format!("{}  ·  {}/s", size(d.got), size(d.speed)),
                    PAUSED => format!("Paused  ·  {} of {}", size(d.got), size(total)),
                    DONE => format!("{}  ·  {} {}", size(total), crate::downloads::day_name(crate::downloads::day_of(d.when)), crate::downloads::clock(d.when)),
                    _ => "Stopped before it finished".to_string(),
                };
                b.text(&note, cx + 56.0 * k, ry + 38.0 * k, 11.5 * k, strip::HAZE, room, false);
                if live && d.total > 0 {
                    let bar = [cx + 56.0 * k, (ry + line - 9.0 * k).round(), room, (3.0 * k).round()];
                    b.scene.quads.push(Quad { rect: bar, fill: white(0.1), radius: 1.5 * k, ..Default::default() });
                    let p = (d.got as f32 / d.total as f32).clamp(0.0, 1.0);
                    b.scene.quads.push(Quad { rect: [bar[0], bar[1], (bar[2] * p).max(3.0 * k), bar[3]], fill: tone(warm(), if d.state == PAUSED { 0.45 } else { 0.95 }), radius: 1.5 * k, ..Default::default() });
                }
                let btn = (32.0 * k).round();
                let step = btn + (2.0 * k).round();
                let by = (ry + (line - btn) / 2.0).round();
                if live {
                    let x0 = right - step * 2.0 + (2.0 * k).round();
                    b.tool([x0, by, btn, btn], if d.state == PAUSED { "play" } else { "pause" }, Act::DlToggle(i), true, false);
                    b.tool([x0 + step, by, btn, btn], "x", Act::DlCancel(i), true, true);
                } else if d.state == DONE {
                    let x0 = right - step * 3.0 + (2.0 * k).round();
                    b.tool([x0, by, btn, btn], "external-link", Act::DlOpen(i), true, false);
                    b.tool([x0 + step, by, btn, btn], "folder", Act::DlReveal(i), true, false);
                    b.tool([x0 + step * 2.0, by, btn, btn], "trash-2", Act::DlDrop(i), true, true);
                } else {
                    b.tool([right - btn + (2.0 * k).round(), by, btn, btn], "trash-2", Act::DlDrop(i), true, true);
                }
            }
            y += hh;
        }
        _ => {
            let now = store::setting("search").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "google".to_string());
            let th = (78.0 * k).round();
            let hh = (71.0 * k).round() + th + 24.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Search engine", "Used when you type words instead of an address.");
            let space = (10.0 * k).round();
            let tw = ((cw - 44.0 * k - space * 3.0) / 4.0).floor();
            for (i, (name, id)) in ENGINES.iter().enumerate() {
                let tile = [(cx + 22.0 * k + i as f32 * (tw + space)).round(), (top + 4.0 * k).round(), tw, th];
                let on = *id == now;
                let hot = b.zone(tile, Act::Search(id));
                b.scene.quads.push(Quad { rect: tile, fill: white(if on { 0.13 } else if hot { 0.08 } else { 0.04 }), line: if on { tone(warm(), 0.85) } else { white(0.07) }, radius: (14.0 * k).round(), border: if on { 1.5 } else { 1.0 }, ..Default::default() });
                let key = store::host_key(shell::ENGINE_HOSTS[i]);
                store::load_icon(key);
                strip::site(&mut b.scene, key, name, tile[0] + (tw / 2.0).round(), tile[1] + (29.0 * k).round(), 22.0 * k, 0);
                b.scene.labels.push(Label { text: name.to_string(), x: tile[0] + tw / 2.0, y: tile[1] + (59.0 * k).round(), size: 12.5 * k, color: if on { INK } else { strip::SOFT }, width: tw, bold: on, side: 3, ..Default::default() });
            }
            y += hh + gap;
            let list = shell::shortcuts();
            let custom = store::setting("shortcuts").is_some_and(|v| v.is_array());
            let form = form_of(|w| matches!(w, What::Shortcut(_)));
            let line = (44.0 * k).round();
            let head = if form.is_some() { (142.0 * k).round() } else { (50.0 * k).round() };
            let hh = (71.0 * k).round() + head + list.len().max(1) as f32 * line + 10.0 * k;
            let top = b.sheet_card(cx, y, cw, hh, "Site shortcuts", "Type the keyword before your words to search that site directly, like gh tokio.");
            match &form {
                Some(form) => b.form(cx, top + 4.0 * k, cw, form),
                None => {
                    let used = b.pill(cx + 22.0 * k, top + 4.0 * k, "plus", "Add a shortcut", Act::FormOpen(What::Shortcut(None)));
                    if custom {
                        b.pill(cx + 22.0 * k + used + 8.0 * k, top + 4.0 * k, "rotate-cw", "Back to the defaults", Act::ShortReset);
                    }
                }
            }
            let editing = form.as_ref().and_then(|f| if let What::Shortcut(i) = f.what { i } else { None });
            let rows = top + head;
            if list.is_empty() {
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, rows.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                b.text("No shortcuts. Add one above.", cx + 22.0 * k, rows + line / 2.0, 12.5 * k, strip::HAZE, cw - 44.0 * k, false);
            }
            for (i, (word, name, url)) in list.iter().enumerate() {
                let ry = rows + i as f32 * line;
                b.scene.quads.push(Quad { rect: [cx + 22.0 * k, ry.round(), cw - 44.0 * k, 1.0], fill: white(0.07), ..Default::default() });
                if editing == Some(i) {
                    b.scene.quads.push(Quad { rect: [cx + 12.0 * k, ry + 3.0 * k, cw - 24.0 * k, line - 5.0 * k], fill: tone(warm(), 0.08), radius: (10.0 * k).round(), ..Default::default() });
                }
                let host = store::host(url);
                let key = store::host_key(&host);
                store::load_icon(key);
                strip::site(&mut b.scene, key, &host, cx + 33.0 * k, ry + line / 2.0, 20.0 * k, 0);
                b.text(name, cx + 56.0 * k, ry + line / 2.0, 13.5 * k, INK, 150.0 * k, false);
                let kw = (word.chars().count() as f32 * 7.4 * k + 22.0 * k).round();
                let chip = [(cx + 216.0 * k).round(), (ry + (line - 27.0 * k) / 2.0).round(), kw, (27.0 * k).round()];
                b.scene.quads.push(Quad { rect: chip, fill: white(0.1), radius: (8.0 * k).round(), ..Default::default() });
                b.scene.labels.push(Label { text: word.to_string(), x: chip[0] + kw / 2.0, y: chip[1] + chip[3] / 2.0, size: 11.5 * k, color: DIM, width: kw, face: 2, side: 3, ..Default::default() });
                if cw > 600.0 * k {
                    b.scene.labels.push(Label { text: format!("{word} misty mountains"), x: right - 84.0 * k, y: ry + line / 2.0, size: 12.0 * k, color: strip::HAZE, width: 220.0 * k, side: 4, ..Default::default() });
                }
                let btn = (32.0 * k).round();
                let by = (ry + (line - btn) / 2.0).round();
                b.tool([right - btn * 2.0 - 2.0 * k, by, btn, btn], "pencil", Act::FormOpen(What::Shortcut(Some(i))), true, false);
                b.tool([right - btn, by, btn, btn], "trash-2", Act::ShortDrop(i), true, true);
            }
            y += hh;
        }
    }
    let reach = (y + scroll + 40.0 * k - floor).max(0.0);
    let kept: Vec<([f32; 4], Act)> = b.zones.drain(first..).filter(|(r, _)| r[1] + r[3] > ceil + 2.0 && r[1] < floor - 2.0).collect();
    b.zones.extend(kept);
    (sheet, reach)
}

fn flip(key: &str) {
    store::set_setting(key, json!(!limit::flag(key)));
}

fn apply(act: &Act, rect: [f32; 4], x: f32) {
    let p = ((x - rect[0]) / rect[2].max(1.0)).clamp(0.0, 1.0);
    match act {
        Act::RamTrack => {
            let mb = ((p * 4096.0 / 128.0).round() * 128.0).clamp(512.0, 4096.0) as u32;
            if store::limit() == mb {
                return;
            }
            store::set_setting("limit_mb", json!(mb));
        }
        Act::CpuTrack => {
            let pct = (p * 100.0).round().clamp(5.0, 100.0) as u32;
            if limit::cpu() == pct && limit::flag("cpu_on") {
                return;
            }
            store::set_setting("cpu_pct", json!(pct));
            store::set_setting("cpu_on", json!(true));
            limit::apply();
        }
        Act::Mist => {
            let amount = (p * 30.0).round() / 20.0;
            if paint::mist() == amount {
                return;
            }
            paint::set_mist(amount);
            store::set_setting("mist", json!(amount));
        }
        _ => {}
    }
}

fn at(x: f32, y: f32) -> Option<usize> {
    STATE.with(|s| s.borrow().zones.iter().rposition(|(r, _)| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]))
}

thread_local! {
    static CURSOR: std::cell::Cell<(f32, f32)> = const { std::cell::Cell::new((-1.0, -1.0)) };
}

pub fn hover(x: f32, y: f32) {
    CURSOR.set((x, y));
    let drag = STATE.with(|s| s.borrow().drag.clone());
    if let Some((act, rect)) = drag {
        apply(&act, rect, x);
        return draw();
    }
    let next = at(x, y);
    if STATE.with(|s| std::mem::replace(&mut s.borrow_mut().hover, next)) != next {
        draw();
    }
}

pub fn wheel(delta: f32) {
    let moved = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let reach = s.reach;
        let scroll = match s.kind {
            Some(Kind::Settings) => &mut s.scroll,
            Some(Kind::Exts) => &mut s.ext_scroll,
            _ => return false,
        };
        let next = (*scroll - delta * 0.7).clamp(0.0, reach);
        std::mem::replace(scroll, next) != next
    });
    if moved {
        draw();
        let (x, y) = CURSOR.get();
        let next = at(x, y);
        if STATE.with(|s| std::mem::replace(&mut s.borrow_mut().hover, next)) != next {
            draw();
        }
    }
}

pub fn key(code: i32, ctrl: bool, shift: bool, alt: bool) -> bool {
    if matches!(STATE.with(|s| s.borrow().kind), Some(Kind::Space(_))) {
        match code {
            0x0D => save_space(),
            0x08 => {
                STATE.with(|s| {
                    if let Some(edit) = s.borrow_mut().edit.as_mut() {
                        edit.name.pop();
                    }
                });
                draw();
            }
            0x1B => return false,
            _ => {}
        }
        return true;
    }
    if STATE.with(|s| s.borrow().kind) == Some(Kind::Vault) {
        let used = vault::key(code);
        draw();
        return used;
    }
    if searching() {
        let used = match code {
            0x08 if ctrl && !alt => QUERY.with(|q| q.borrow_mut().clear()) == (),
            0x08 => QUERY.with(|q| q.borrow_mut().pop()).is_some(),
            0x1B => {
                let had = QUERY.with(|q| std::mem::take(&mut *q.borrow_mut())).len() > 0;
                had || SITE.with(|s| std::mem::take(&mut *s.borrow_mut())).len() > 0 || RANGE.replace(0) != 0
            }
            0x56 if ctrl && !alt => match crate::bar::paste(shell::window()) {
                Some(text) => {
                    let line = text.lines().next().unwrap_or("").trim().to_string();
                    QUERY.with(|q| {
                        let mut q = q.borrow_mut();
                        let room = 120usize.saturating_sub(q.chars().count());
                        q.extend(line.chars().take(room));
                    });
                    true
                }
                None => false,
            },
            _ => false,
        };
        if used {
            STATE.with(|s| s.borrow_mut().scroll = 0.0);
            draw();
            return true;
        }
    }
    if STATE.with(|s| s.borrow().form.is_some()) {
        match code {
            0x0D => save_form(),
            0x1B => STATE.with(|s| s.borrow_mut().form = None),
            0x08 => STATE.with(|s| {
                if let Some(form) = s.borrow_mut().form.as_mut() {
                    let at = form.focus;
                    if let Some(field) = form.fields.get_mut(at) {
                        field.pop();
                    }
                }
            }),
            0x09 => STATE.with(|s| {
                if let Some(form) = s.borrow_mut().form.as_mut() {
                    let n = form.fields.len().max(1);
                    form.focus = if shift { (form.focus + n - 1) % n } else { (form.focus + 1) % n };
                }
            }),
            0x56 if ctrl && !alt => {
                if let Some(text) = crate::bar::paste(shell::window()) {
                    STATE.with(|s| {
                        if let Some(form) = s.borrow_mut().form.as_mut() {
                            let at = form.focus;
                            let most = cap(form);
                            if let Some(field) = form.fields.get_mut(at) {
                                let room = most.saturating_sub(field.chars().count());
                                field.extend(text.chars().filter(|c| !c.is_control()).take(room));
                            }
                        }
                    });
                }
            }
            _ if ctrl || alt => return false,
            _ => return true,
        }
        draw();
        return true;
    }
    let Some(index) = STATE.with(|s| s.borrow().capture) else {
        return false;
    };
    let Some(action) = cmd::ACTIONS.get(index) else {
        return false;
    };
    match code {
        0x1B => {}
        0x08 | 0x2E => {
            cmd::rebind(action.id, "");
        }
        0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5 => return true,
        _ => {
            if !ctrl && !alt {
                overlay::toast("Hold Ctrl or Alt with the key");
                return true;
            }
            let Some(name) = cmd::key_name(code) else {
                return true;
            };
            let many = matches!(action.id, "ws" | "tab");
            if many && !(0x31..=0x39).contains(&code) {
                overlay::toast("Press it together with a number");
                return true;
            }
            let combo = format!("{}{}", cmd::mods(ctrl, shift, alt), if many { "Digit".to_string() } else { name });
            if let Some(lost) = cmd::rebind(action.id, &combo) {
                overlay::toast(&format!("{lost} lost its shortcut"));
            }
        }
    }
    STATE.with(|s| s.borrow_mut().capture = None);
    draw();
    true
}

pub fn press(x: f32, y: f32) -> bool {
    let hit = at(x, y).and_then(|i| STATE.with(|s| s.borrow().zones.get(i).cloned()));
    let Some((rect, act)) = hit else {
        let b = STATE.with(|s| s.borrow().bounds);
        STATE.with(|s| s.borrow_mut().capture = None);
        draw();
        return x >= b[0] && x < b[0] + b[2] && y >= b[1] && y < b[1] + b[3];
    };
    if !matches!(act, Act::Rebind(_)) {
        STATE.with(|s| s.borrow_mut().capture = None);
    }
    match &act {
        Act::HistOpen(url) => cmd::run(Cmd::OpenNew(url.clone())),
        Act::HistDrop(url) => store::forget(url),
        Act::HistClear => {
            store::forget_all();
            overlay::toast("History cleared");
        }
        Act::Preload(n) => store::set_setting("preload", json!(*n)),
        Act::HistRange(r) => {
            RANGE.set(*r);
            STATE.with(|s| s.borrow_mut().scroll = 0.0);
        }
        Act::HistSite(host) => {
            SITE.with(|s| *s.borrow_mut() = host.clone());
            STATE.with(|s| s.borrow_mut().scroll = 0.0);
        }
        Act::HistDropShown => {
            let query = QUERY.with(|q| q.borrow().clone());
            let site = SITE.with(|s| s.borrow().clone());
            let today = crate::downloads::day_of(store::now());
            let (from, to) = match RANGE.get() {
                1 => (crate::downloads::day_start(today), u64::MAX),
                2 => (crate::downloads::day_start(today - 1), crate::downloads::day_start(today)),
                3 => (crate::downloads::day_start(today - 6), u64::MAX),
                4 => (crate::downloads::day_start(today - 29), u64::MAX),
                _ => (0, u64::MAX),
            };
            let n = store::forget_shown(&query, from, to, &site);
            overlay::toast(&format!("Removed {n} visit{}", if n == 1 { "" } else { "s" }));
        }
        Act::DlFolder => crate::downloads::show_folder(),
        Act::DlClear => crate::downloads::clear(),
        Act::DlToggle(i) => crate::downloads::toggle(*i),
        Act::DlCancel(i) => crate::downloads::cancel(*i),
        Act::DlOpen(i) => crate::downloads::open(*i),
        Act::DlReveal(i) => crate::downloads::reveal(*i),
        Act::DlDrop(i) => crate::downloads::remove(*i),
        Act::Close => return false,
        Act::Section(i) => section(*i),
        Act::Theme(i) => cmd::run(Cmd::Theme(THEMES[*i].0.to_string())),
        Act::Accent(i) => {
            store::set_setting("accent", json!(ACCENTS[*i]));
            paint::set_accent(paint::hex(ACCENTS[*i]));
            shell::refresh_all();
        }
        Act::Pace(p) => {
            store::set_setting("pace", json!(*p as f64 / 100.0));
            paint::set_pace(*p as f32 / 100.0);
        }
        Act::Fog(on) => store::set_setting("ws_fog", json!(on)),
        Act::Shield => {
            block::toggle();
        }
        Act::Stay => {}
        Act::Rail(side) => {
            store::set_setting("rail_side", json!(side));
            shell::relayout();
        }
        Act::SpaceEdit(i) => {
            cmd::run(Cmd::EditSpace(*i));
            return true;
        }
        Act::SpaceNew => {
            cmd::run(Cmd::AskSpace);
            return true;
        }
        Act::SpaceMove(i, by) => shell::move_space(*i, *by),
        Act::SpaceDrop(i) => shell::drop_space(*i),
        Act::SleepAfter(minutes) => store::set_setting("sleep_minutes", json!(minutes)),
        Act::SpaceAfter(minutes) => store::set_setting("space_minutes", json!(minutes)),
        Act::RamOn => store::set_setting("limit_mb", json!(if store::limit() > 0 { 0 } else { 1536 })),
        Act::RamHard => flip("ram_hard"),
        Act::CpuOn => {
            flip("cpu_on");
            limit::apply();
        }
        Act::CpuHard => {
            flip("cpu_hard");
            limit::apply();
        }
        Act::NetOn => {
            flip("net_on");
            shell::throttle();
        }
        Act::Net(kb) => {
            store::set_setting("net_kb", json!(kb));
            shell::throttle();
        }
        Act::RamTrack | Act::CpuTrack | Act::Mist => {
            STATE.with(|s| s.borrow_mut().drag = Some((act.clone(), rect)));
            apply(&act, rect, x);
        }
        Act::Rebind(i) => STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.capture = if s.capture == Some(*i) { None } else { Some(*i) };
        }),
        Act::KeyOn(i) => cmd::switch_key(cmd::ACTIONS[*i].id),
        Act::ResetKeys => {
            cmd::reset_keys();
            overlay::toast("Every shortcut is back to its default");
        }
        Act::Search(id) => store::set_setting("search", json!(id)),
        Act::Sleep(id) => shell::sleep_id(*id),
        Act::Forget(i) => {
            if let Some(host) = vault::hosts().get(*i) {
                vault::forget(host);
                overlay::toast(&format!("Removed {host} from the vault"));
            }
        }
        Act::ExtPin(n) => {
            if let Some(id) = crate::exts::live().get(*n).map(|e| e.id.clone()) {
                crate::exts::toggle_pin(&id);
                strip::refresh();
            }
        }
        Act::ExtToggle(n) => {
            if let Some((id, on)) = crate::exts::flip(*n) {
                shell::exts_set(&id, on);
            }
        }
        Act::ExtOpen(n) => {
            let found = crate::exts::live().get(*n).map(|e| (e.id.clone(), e.popup.clone()));
            overlay::close();
            if let Some((id, url)) = found {
                crate::exts::act(&id);
                if let Some(url) = url {
                    cmd::run(Cmd::Popup(url));
                }
            }
            return true;
        }
        Act::ExtManage => {
            overlay::close();
            cmd::run(Cmd::OpenNew("chrome://extensions/".into()));
            return true;
        }
        Act::ExtMore => {
            overlay::close();
            cmd::run(Cmd::OpenNew("https://chromewebstore.google.com/category/extensions".into()));
            return true;
        }
        Act::SpaceIcon(n) => STATE.with(|s| {
            if let Some(edit) = s.borrow_mut().edit.as_mut() {
                edit.icon = crate::lucide::SPACES[*n].to_string();
            }
        }),
        Act::SpaceTint(n) => STATE.with(|s| {
            if let Some(edit) = s.borrow_mut().edit.as_mut() {
                edit.tilt = SPACE_TINTS[*n];
            }
        }),
        Act::SpaceSave => {
            save_space();
            return true;
        }
        Act::Flag(key, default) => {
            store::set_setting(key, json!(!flag(key, *default)));
            if *key == "notify" {
                shell::notify_sync(None, false);
            }
            shell::refresh_all();
        }
        Act::HomeCount(count) => {
            store::set_setting("home_count", json!(count));
            shell::refresh_all();
        }
        Act::Tempo(key, fps) => {
            store::set_setting(key, json!(fps));
            let read = |key: &str, or: u64| store::setting(key).and_then(|v| v.as_u64()).unwrap_or(or);
            paint::tempo(read("mist_fps", 30), read("mist_away", 0));
        }
        Act::HomeShow => {
            store::set_setting("home_hide", json!([]));
            shell::refresh_all();
        }
        Act::FormOpen(what) => {
            let fields = match what {
                What::Mark(index) => match index.and_then(|i| store::marks().get(i).cloned()) {
                    Some(mark) => vec![mark.name, mark.url],
                    None => vec![String::new(), String::new()],
                },
                What::Shortcut(index) => match index.and_then(|i| shell::shortcuts().get(i).cloned()) {
                    Some(row) => vec![row.0, row.1, row.2],
                    None => vec![String::new(), String::new(), String::new()],
                },
            };
            let was = matches!(what, What::Mark(Some(_))).then(|| (fields[0].clone(), fields[1].clone()));
            STATE.with(|s| {
                let mut s = s.borrow_mut();
                s.form = Some(Form { what: what.clone(), fields, focus: 0, was });
                s.scroll = 0.0;
            });
        }
        Act::FormFocus(i) => STATE.with(|s| {
            if let Some(form) = s.borrow_mut().form.as_mut() {
                form.focus = *i;
            }
        }),
        Act::FormSave => save_form(),
        Act::FormCancel => STATE.with(|s| s.borrow_mut().form = None),
        Act::MarkMove(i, by) => {
            STATE.with(|s| s.borrow_mut().form = None);
            store::move_mark(*i, *by);
            shell::refresh_all();
        }
        Act::MarkDrop(i) => {
            STATE.with(|s| s.borrow_mut().form = None);
            store::remove_mark(*i);
            shell::refresh_all();
        }
        Act::ShortDrop(i) => {
            STATE.with(|s| s.borrow_mut().form = None);
            let mut list = shell::shortcuts();
            if *i < list.len() {
                list.remove(*i);
                shell::set_shortcuts(&list);
            }
        }
        Act::ShortReset => {
            STATE.with(|s| s.borrow_mut().form = None);
            shell::reset_shortcuts();
            shell::refetch_icons();
        }
        Act::SetPin => {
            vault::set_pin();
            return true;
        }
        Act::Data(8, _) => {
            crate::update::check(true);
        }
        Act::Data(what, index) => {
            crate::data::run(*what, *index);
            if !active() {
                return true;
            }
        }
        Act::NotifyReset => {
            shell::notify_sync(None, true);
            store::set_setting("notify_sites", json!({}));
            overlay::toast("Every site will ask again");
        }
        Act::SpaceDelete => {
            let index = STATE.with(|s| s.borrow().edit.as_ref().and_then(|e| e.index));
            overlay::close();
            if let Some(i) = index {
                cmd::run(Cmd::DropSpace(i));
            }
            return true;
        }
    }
    draw();
    true
}

pub fn release() {
    STATE.with(|s| s.borrow_mut().drag = None);
}

pub fn dragging() -> bool {
    STATE.with(|s| s.borrow().drag.is_some())
}
