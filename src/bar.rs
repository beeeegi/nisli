use crate::cmd::{self, Cmd};
use crate::paint::{self, DIM, FAINT, INK, Label, Picture, Quad, Scene, white};
use crate::{shell, store};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData};
use windows_sys::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetDoubleClickTime, GetKeyState};
use windows_sys::Win32::UI::WindowsAndMessaging::GetMessageTime;

const TEXT: u32 = 13;
const MOST: usize = 8;

#[derive(Clone)]
enum Go {
    Submit(String),
    Tab(usize),
    Do(Cmd),
}

struct Row {
    glyph: &'static str,
    icon: u64,
    title: String,
    note: String,
    go: Go,
}

struct Bar {
    rows: Vec<Row>,
    pick: Option<usize>,
    zones: Vec<[f32; 4]>,
}

thread_local! {
    static BAR: RefCell<Bar> = const { RefCell::new(Bar { rows: Vec::new(), pick: None, zones: Vec::new() }) };
    static DRAG: Cell<bool> = const { Cell::new(false) };
    static TAPS: Cell<(i32, usize, u8)> = const { Cell::new((0, 0, 0)) };
}

pub enum Outcome {
    Stay,
    Close,
    Run(Cmd),
}

fn looks_like_url(text: &str) -> bool {
    text.contains("://") || text.starts_with("chrome:") || (text.contains('.') && !text.contains(' ')) || shell::local(text)
}

pub fn suggest() {
    let Some((text, chosen, find)) = paint::edit(|s| (s.text.clone(), s.chosen, s.find)) else {
        return;
    };
    if find {
        crate::overlay::sought(&text);
        if text.is_empty() {
            paint::edit(|s| s.found = (0, 0));
        }
        shell::find(&text, true, false);
        BAR.with(|b| {
            let mut b = b.borrow_mut();
            b.rows.clear();
            b.pick = None;
        });
        draw();
        return;
    }
    let query = if chosen { String::new() } else { text.trim().to_lowercase() };
    let mut rows = Vec::new();
    if query.is_empty() {
        for (i, tab) in shell::briefs().into_iter().enumerate() {
            if rows.len() >= 4 {
                break;
            }
            if !tab.active && !tab.url.is_empty() {
                rows.push(Row { glyph: "globe", icon: tab.icon, title: tab.title, note: "Switch to tab".to_string(), go: Go::Tab(i) });
            }
        }
        for (name, keys, _, cmd) in cmd::commands().into_iter().filter(|c| matches!(c.3, Cmd::NewTab | Cmd::Reopen | Cmd::Extensions | Cmd::Keys)) {
            rows.push(Row { glyph: "terminal", icon: 0, title: name.to_string(), note: keys.to_string(), go: Go::Do(cmd) });
        }
    } else {
        let typed = text.trim().to_string();
        if let Some(name) = text.trim_start().strip_prefix("workspace ").map(str::trim).filter(|n| !n.is_empty()) {
            rows.push(Row { glyph: "plus", icon: 0, title: format!("Create workspace {name}"), note: "Enter".to_string(), go: Go::Do(Cmd::NewSpace(name.to_string())) });
        }
        if looks_like_url(&typed) {
            rows.push(Row { glyph: "globe", icon: 0, title: typed.clone(), note: "Open".to_string(), go: Go::Submit(typed) });
        } else if shell::search_note(&typed).starts_with("Open ") {
            rows.push(Row { glyph: "globe", icon: 0, title: typed.clone(), note: shell::search_note(&typed), go: Go::Submit(typed) });
        } else {
            rows.push(Row { glyph: "search", icon: 0, title: typed.clone(), note: shell::search_note(&typed), go: Go::Submit(typed) });
        }
        let words: Vec<&str> = query.split_whitespace().collect();
        let mut found = 0;
        for (name, keys, tags, cmd) in cmd::commands() {
            let hay = format!("{} {}", name.to_lowercase(), tags);
            if found < 3 && words.iter().all(|w| hay.contains(w)) {
                rows.push(Row { glyph: "terminal", icon: 0, title: name.to_string(), note: keys.to_string(), go: Go::Do(cmd) });
                found += 1;
            }
        }
        let mut seen: Vec<String> = Vec::new();
        for (i, tab) in shell::briefs().into_iter().enumerate() {
            if rows.len() >= MOST - 2 {
                break;
            }
            if !tab.url.is_empty() && (tab.title.to_lowercase().contains(&query) || tab.url.to_lowercase().contains(&query)) {
                seen.push(tab.url.clone());
                rows.push(Row { glyph: "globe", icon: tab.icon, title: tab.title, note: "Switch to tab".to_string(), go: Go::Tab(i) });
            }
        }
        for (title, url) in store::recall(&query, 4) {
            if rows.len() >= MOST - 2 {
                break;
            }
            if seen.contains(&url) {
                continue;
            }
            let key = store::host_key(&store::host(&url));
            store::load_icon(key);
            rows.push(Row { glyph: "history", icon: key, title, note: store::host(&url), go: Go::Submit(url) });
        }
        if query.chars().count() >= 3 {
            for (title, url, snippet) in crate::rewind::search(&query, 3) {
                if rows.len() >= MOST || seen.contains(&url) || rows.iter().any(|r| matches!(&r.go, Go::Submit(u) if *u == url)) {
                    continue;
                }
                let key = store::host_key(&store::host(&url));
                store::load_icon(key);
                rows.push(Row { glyph: "history", icon: key, title, note: snippet, go: Go::Submit(url) });
            }
        }
    }
    BAR.with(|b| {
        let mut b = b.borrow_mut();
        b.pick = if query.is_empty() || rows.is_empty() { None } else { Some(0) };
        b.rows = rows;
    });
    draw();
}

fn draw() {
    let Some((anchor, k)) = paint::edit(|s| (paint::anchor_of(s), s.scale)) else {
        return;
    };
    let mut scene = Scene::default();
    let mut zones = Vec::new();
    let count = BAR.with(|b| {
        let b = b.borrow();
        let g = paint::bar_box(anchor, k, b.rows.len());
        if b.rows.is_empty() {
            return 0;
        }
        scene.quads.push(Quad { rect: [g.x + 12.0 * k, g.y + g.row, g.w - 24.0 * k, 1.0], fill: white(0.08), ..Default::default() });
        let mut top = g.y + g.row + 4.0 * k;
        for (i, row) in b.rows.iter().enumerate() {
            let rect = [g.x + 6.0 * k, top, g.w - 12.0 * k, 42.0 * k];
            let mid = top + 21.0 * k;
            if b.pick == Some(i) {
                scene.quads.push(Quad { rect, fill: white(0.09), radius: 9.0 * k, ..Default::default() });
            }
            if row.icon != 0 && paint::has_icon(row.icon) {
                let side = (16.0 * k).round();
                scene.pictures.push(Picture {
                    key: row.icon,
                    rect: [(rect[0] + 12.0 * k).round(), (mid - side / 2.0).round(), side, side],
                    slot: 0,
                    side: 0,
                    ..Default::default()
                });
            } else {
                crate::strip::ico(&mut scene, row.glyph, rect[0] + 20.0 * k, mid, 16.0 * k, DIM, 0, 0);
            }
            let note = (row.note.chars().count() as f32 * 7.0 + 16.0) * k;
            scene.labels.push(Label {
                text: row.title.clone(),
                x: rect[0] + 38.0 * k,
                y: mid,
                size: 14.0 * k,
                color: INK,
                width: rect[2] - 38.0 * k - note - 14.0 * k,
                ..Default::default()
            });
            scene.labels.push(Label {
                text: row.note.clone(),
                x: rect[0] + rect[2] - note,
                y: mid,
                size: 12.0 * k,
                color: DIM,
                width: note,
                ..Default::default()
            });
            zones.push(rect);
            top += 44.0 * k;
        }
        scene.labels.push(Label {
            text: "↑ ↓ to move      Enter to open      Esc to close      type a command name for more".to_string(),
            x: g.x + 18.0 * k,
            y: top + 16.0 * k,
            size: 11.5 * k,
            color: FAINT,
            width: g.w - 36.0 * k,
            ..Default::default()
        });
        b.rows.len()
    });
    BAR.with(|b| b.borrow_mut().zones = zones);
    paint::edit(|s| {
        s.bar_rows = count;
        s.bar_scene = scene;
    });
}

fn at(x: f32, y: f32) -> Option<usize> {
    BAR.with(|b| b.borrow().zones.iter().position(|r| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]))
}

fn inside(x: f32, y: f32) -> bool {
    let rows = BAR.with(|b| b.borrow().rows.len());
    paint::edit(|s| {
        let g = paint::bar_box(paint::anchor_of(s), s.scale, rows);
        x >= g.x && x < g.x + g.w && y >= g.y && y < g.y + g.h
    })
    .unwrap_or(false)
}

fn run(index: Option<usize>) -> Outcome {
    let go = index.and_then(|i| BAR.with(|b| b.borrow().rows.get(i).map(|r| r.go.clone())));
    let (text, chosen) = paint::edit(|s| (s.text.clone(), s.chosen)).unwrap_or_default();
    match go {
        Some(Go::Tab(i)) => Outcome::Run(Cmd::Activate(i)),
        Some(Go::Do(cmd)) => Outcome::Run(cmd),
        Some(Go::Submit(text)) => {
            shell::submit(&text);
            Outcome::Close
        }
        None if !chosen => {
            shell::submit(&text);
            Outcome::Close
        }
        None => Outcome::Close,
    }
}

fn pick(next: Option<usize>) {
    let changed = BAR.with(|b| {
        let mut b = b.borrow_mut();
        let changed = b.pick != next;
        b.pick = next;
        changed
    });
    if changed {
        draw();
    }
}

pub fn hover(x: f32, y: f32) {
    if let Some(i) = at(x, y) {
        pick(Some(i));
    }
}

fn field(x: f32, y: f32) -> bool {
    let rows = BAR.with(|b| b.borrow().rows.len());
    paint::edit(|s| {
        let g = paint::bar_box(paint::anchor_of(s), s.scale, rows);
        x >= g.x && x < g.x + g.w && y >= g.y && y < g.y + g.row
    })
    .unwrap_or(false)
}

fn near(x: f32) -> usize {
    paint::edit(|s| {
        let mut best = (s.text.len(), f32::MAX);
        for (at, sx) in s.stops.iter() {
            let gap = (sx - x).abs();
            if gap < best.1 && *at <= s.text.len() && s.text.is_char_boundary(*at) {
                best = (*at, gap);
            }
        }
        best.0
    })
    .unwrap_or(0)
}

fn tap(x: f32) {
    let at = near(x);
    let shift = unsafe { GetKeyState(0x10) } < 0;
    let now = unsafe { GetMessageTime() };
    let (when, last, count) = TAPS.get();
    let quick = now.wrapping_sub(when) >= 0 && (now.wrapping_sub(when) as u32) < unsafe { GetDoubleClickTime() } && last == at;
    let count = if quick { count % 3 + 1 } else { 1 };
    TAPS.set((now, at, count));
    let was = paint::edit(|s| {
        let was = s.chosen;
        let end = s.text.len();
        let from = if was { end } else { s.caret.min(end) };
        s.chosen = false;
        match count {
            2 => {
                let head = s.text[..at].rfind(GAPS).map(|i| i + 1).unwrap_or(0);
                let tail = at + s.text[at..].find(GAPS).unwrap_or(end - at);
                s.mark = (head != tail).then_some(head);
                s.caret = tail;
            }
            3 => {
                s.mark = None;
                s.caret = end;
                s.chosen = end > 0;
            }
            _ => {
                s.mark = if shift { Some(s.mark.unwrap_or(if was { 0 } else { from })) } else { Some(at) };
                s.caret = at;
            }
        }
        was != s.chosen
    });
    DRAG.set(count == 1);
    if was == Some(true) {
        suggest();
    }
}

pub fn dragging() -> bool {
    DRAG.get()
}

pub fn drag(x: f32) {
    let at = near(x);
    paint::edit(|s| s.caret = at);
}

pub fn lift() {
    DRAG.set(false);
    paint::edit(|s| {
        if s.mark == Some(s.caret) {
            s.mark = None;
        }
    });
}

pub fn click(x: f32, y: f32) -> Outcome {
    match at(x, y) {
        Some(i) => run(Some(i)),
        None if field(x, y) => {
            tap(x);
            Outcome::Stay
        }
        None if inside(x, y) => Outcome::Stay,
        None => Outcome::Close,
    }
}

fn edge(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

fn picked(s: &paint::Pane) -> Option<(usize, usize)> {
    if s.chosen {
        return (!s.text.is_empty()).then_some((0, s.text.len()));
    }
    let at = edge(&s.text, s.caret);
    let mark = edge(&s.text, s.mark?);
    (mark != at).then_some((mark.min(at), mark.max(at)))
}

fn spot(s: &mut paint::Pane) -> usize {
    let range = picked(s);
    s.chosen = false;
    s.mark = None;
    let at = match range {
        Some((from, to)) => {
            s.text.replace_range(from..to, "");
            from
        }
        None => edge(&s.text, s.caret),
    };
    s.caret = at;
    at
}

fn put(s: &mut paint::Pane, text: &str) {
    let at = spot(s);
    s.text.insert_str(at, text);
    s.caret = at + text.len();
}

const GAPS: [char; 3] = [' ', '/', '.'];

fn back(text: &str, from: usize, word: bool) -> usize {
    let head = &text[..from];
    if !word {
        return head.char_indices().next_back().map(|(i, _)| i).unwrap_or(0);
    }
    head.trim_end_matches(GAPS).rfind(GAPS).map(|i| i + 1).unwrap_or(0)
}

fn ahead(text: &str, from: usize, word: bool) -> usize {
    let tail = &text[from..];
    if !word {
        return from + tail.chars().next().map(char::len_utf8).unwrap_or(0);
    }
    let skip = tail.len() - tail.trim_start_matches(GAPS).len();
    from + tail[skip..].find(GAPS).map(|i| skip + i).unwrap_or(tail.len())
}

pub fn typed(c: char) {
    paint::edit(|s| put(s, c.encode_utf8(&mut [0; 4])));
    suggest();
}

pub fn key(code: usize, hwnd: HWND) -> Outcome {
    let alt = unsafe { GetKeyState(0x12) } < 0;
    press(code, unsafe { GetKeyState(0x11) } < 0 && !alt, unsafe { GetKeyState(0x10) } < 0, hwnd)
}

pub fn press(code: usize, ctrl: bool, shift: bool, hwnd: HWND) -> Outcome {
    if paint::edit(|s| s.find).unwrap_or(false) {
        let text = paint::edit(|s| s.text.clone()).unwrap_or_default();
        match code {
            0x0D | 0x72 => {
                shell::find(&text, !shift, true);
                return Outcome::Stay;
            }
            0x28 => {
                shell::find(&text, true, true);
                return Outcome::Stay;
            }
            0x26 => {
                shell::find(&text, false, true);
                return Outcome::Stay;
            }
            0x46 if ctrl => {
                paint::edit(|s| {
                    s.chosen = !s.text.is_empty();
                    s.mark = None;
                    s.caret = s.text.len();
                });
                return Outcome::Stay;
            }
            0x4B | 0x4C if ctrl => {
                crate::overlay::close();
                return Outcome::Run(if code == 0x4B { Cmd::Bar } else { Cmd::Address });
            }
            _ => {}
        }
    }
    match code {
        0x1B => return Outcome::Close,
        0x0D => return run(BAR.with(|b| b.borrow().pick)),
        0x4B | 0x4C if ctrl => return Outcome::Close,
        0x26 | 0x28 => {
            let next = BAR.with(|b| {
                let b = b.borrow();
                let n = b.rows.len() as i32;
                if n == 0 {
                    return None;
                }
                let by = if code == 0x28 { 1 } else { -1 };
                let from = b.pick.map(|p| p as i32).unwrap_or(if by > 0 { -1 } else { n });
                Some((from + by).rem_euclid(n) as usize)
            });
            pick(next);
        }
        0x08 => {
            paint::edit(|s| {
                let had = picked(s).is_some();
                let at = spot(s);
                if !had {
                    let from = back(&s.text, at, ctrl);
                    s.text.replace_range(from..at, "");
                    s.caret = from;
                }
            });
            suggest();
        }
        0x2E => {
            paint::edit(|s| {
                let had = picked(s).is_some();
                let at = spot(s);
                if !had {
                    let to = ahead(&s.text, at, ctrl);
                    s.text.replace_range(at..to, "");
                }
            });
            suggest();
        }
        0x58 if ctrl => {
            if let Some(Some(text)) = paint::edit(|s| picked(s).map(|(from, to)| s.text[from..to].to_string())) {
                copy(hwnd, &text);
                paint::edit(|s| {
                    spot(s);
                });
                suggest();
            }
        }
        0x41 if ctrl => {
            paint::edit(|s| {
                s.chosen = !s.text.is_empty();
                s.mark = None;
                s.caret = s.text.len();
            });
            suggest();
        }
        0x43 if ctrl => {
            if let Some(Some(text)) = paint::edit(|s| picked(s).map(|(from, to)| s.text[from..to].to_string())) {
                copy(hwnd, &text);
            }
        }
        0x56 if ctrl => {
            if let Some(clip) = paste(hwnd) {
                let line = clip.lines().next().unwrap_or("").trim().to_string();
                paint::edit(|s| put(s, &line));
                suggest();
            }
        }
        0x23 | 0x24 | 0x25 | 0x27 => {
            let was = paint::edit(|s| {
                let was = s.chosen;
                let range = picked(s);
                s.chosen = false;
                let end = s.text.len();
                let at = if was { end } else { edge(&s.text, s.caret) };
                if was {
                    s.mark = shift.then_some(0);
                }
                let next = match (code, range.filter(|_| !shift)) {
                    (0x24, _) => 0,
                    (0x23, _) => end,
                    (0x25, Some((from, _))) => from,
                    (0x27, Some((_, to))) => to,
                    (0x25, None) => back(&s.text, at, ctrl),
                    _ => ahead(&s.text, at, ctrl),
                };
                if !shift {
                    s.mark = None;
                } else if s.mark.is_none() {
                    s.mark = Some(at);
                }
                s.caret = next;
                was
            });
            if was == Some(true) {
                suggest();
            }
        }
        _ => {}
    }
    Outcome::Stay
}

pub fn paste(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return None;
        }
        let handle = GetClipboardData(TEXT);
        let mut out = None;
        if !handle.is_null() {
            let data = GlobalLock(handle) as *const u16;
            if !data.is_null() {
                let mut len = 0;
                while *data.add(len) != 0 {
                    len += 1;
                }
                out = Some(String::from_utf16_lossy(std::slice::from_raw_parts(data, len)));
                GlobalUnlock(handle);
            }
        }
        CloseClipboard();
        out
    }
}

pub fn copy(hwnd: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        if OpenClipboard(hwnd) == 0 {
            return;
        }
        EmptyClipboard();
        let handle = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
        if !handle.is_null() {
            let data = GlobalLock(handle) as *mut u16;
            if !data.is_null() {
                std::ptr::copy_nonoverlapping(wide.as_ptr(), data, wide.len());
                GlobalUnlock(handle);
                SetClipboardData(TEXT, handle);
            }
        }
        CloseClipboard();
    }
}
