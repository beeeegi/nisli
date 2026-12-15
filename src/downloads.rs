use crate::cmd::Cmd;
use crate::{overlay, panel, store};
use cef::*;
use serde_json::{Value, json};
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::Path;

pub const GOING: u8 = 0;
pub const DONE: u8 = 1;
pub const STOPPED: u8 = 2;
pub const PAUSED: u8 = 3;

#[derive(Clone)]
pub struct Item {
    pub id: u32,
    pub name: String,
    pub path: String,
    pub url: String,
    pub got: i64,
    pub total: i64,
    pub speed: i64,
    pub state: u8,
    pub when: u64,
    live: bool,
    private: bool,
}

thread_local! {
    static LIST: RefCell<Vec<Item>> = const { RefCell::new(Vec::new()) };
    static CALLS: RefCell<Option<HashMap<u32, DownloadItemCallback>>> = const { RefCell::new(None) };
    static SOURCES: RefCell<Vec<(u32, i32, bool)>> = const { RefCell::new(Vec::new()) };
    static PARKED: RefCell<Vec<(u32, Browser)>> = const { RefCell::new(Vec::new()) };
}

pub fn close_later(id: u32, bid: i32, page: bool) {
    SOURCES.with(|s| s.borrow_mut().push((id, bid, page)));
}

fn release(id: u32) {
    let gone = PARKED.with(|p| {
        let mut p = p.borrow_mut();
        let at = p.iter().position(|e| e.0 == id)?;
        Some(p.remove(at).1)
    });
    if let Some(host) = gone.and_then(|b| b.host()) {
        host.close_browser(1);
    }
}

fn file() -> std::path::PathBuf {
    Path::new(store::root()).join("downloads.json")
}

pub fn load() {
    let list: Vec<Item> = store::load(&file())
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            let state = v.get("state")?.as_u64()? as u8;
            Some(Item {
                id: 0,
                name: v.get("name")?.as_str()?.to_string(),
                path: v.get("path")?.as_str()?.to_string(),
                url: v.get("url")?.as_str()?.to_string(),
                got: v.get("got")?.as_i64()?,
                total: v.get("total")?.as_i64()?,
                speed: 0,
                state: if state == DONE { DONE } else { STOPPED },
                when: v.get("when")?.as_u64()?,
                live: false,
                private: false,
            })
        })
        .collect();
    LIST.with(|l| *l.borrow_mut() = list);
}

fn save() {
    let list = LIST.with(|l| {
        Value::Array(
            l.borrow()
                .iter()
                .filter(|d| !d.private)
                .take(200)
                .map(|d| json!({ "name": d.name, "path": d.path, "url": d.url, "got": d.got, "total": d.total, "state": d.state, "when": d.when }))
                .collect(),
        )
    });
    let _ = store::save(&file(), list.to_string().as_bytes());
}

pub fn list() -> Vec<Item> {
    LIST.with(|l| l.borrow().clone())
}

pub fn busy() -> bool {
    LIST.with(|l| l.borrow().iter().any(|d| d.live && matches!(d.state, GOING | PAUSED)))
}

pub fn folder() -> String {
    use windows_sys::Win32::System::Com::CoTaskMemFree;
    use windows_sys::Win32::UI::Shell::{FOLDERID_Downloads, SHGetKnownFolderPath};
    let mut path = std::ptr::null_mut();
    let ok = unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, 0, std::ptr::null_mut(), &mut path) } == 0 && !path.is_null();
    let found = ok.then(|| unsafe { String::from_utf16_lossy(std::slice::from_raw_parts(path, (0..).take_while(|&i| *path.add(i) != 0).count())) });
    unsafe { CoTaskMemFree(path.cast()) };
    found.unwrap_or_else(|| {
        let home = std::env::var("USERPROFILE").unwrap_or_default();
        format!("{home}\\Downloads")
    })
}

pub fn free_path(name: &str) -> String {
    let clean: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let dir = folder();
    let _ = std::fs::create_dir_all(&dir);
    let base = Path::new(&dir).join(&clean);
    if !base.exists() {
        return base.to_string_lossy().to_string();
    }
    let stem = base.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let ext = base.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for n in 1..1000 {
        let next = Path::new(&dir).join(format!("{stem} ({n}){ext}"));
        if !next.exists() {
            return next.to_string_lossy().to_string();
        }
    }
    base.to_string_lossy().to_string()
}

pub fn update(item: &DownloadItem, callback: Option<&DownloadItemCallback>, private: bool) {
    if item.is_valid() == 0 {
        return;
    }
    let id = item.id();
    let path = CefString::from(&item.full_path()).to_string();
    let suggested = CefString::from(&item.suggested_file_name()).to_string();
    let name = Path::new(&path).file_name().map(|n| n.to_string_lossy().to_string()).filter(|n| !n.is_empty()).unwrap_or(suggested);
    let url = CefString::from(&item.original_url()).to_string();
    if url.starts_with("https://clients2.google.com/service/update2/crx") {
        return;
    }
    let state = if item.is_complete() != 0 {
        DONE
    } else if item.is_canceled() != 0 || item.is_interrupted() != 0 {
        STOPPED
    } else if item.is_paused() != 0 {
        PAUSED
    } else {
        GOING
    };
    let written = !CefString::from(&item.full_path()).to_string().is_empty() && (item.received_bytes() > 0 || item.is_complete() != 0 || item.is_canceled() != 0);
    let gone = item.is_complete() != 0 || item.is_canceled() != 0 || item.is_interrupted() != 0;
    if written || gone {
        let due = SOURCES.with(|s| {
            let mut s = s.borrow_mut();
            let at = s.iter().position(|e| e.0 == id)?;
            Some(s.remove(at))
        });
        if let Some((_, bid, page)) = due {
            if let Some(browser) = crate::shell::park(bid, page) {
                PARKED.with(|p| p.borrow_mut().push((id, browser)));
            }
        }
    }
    if gone {
        release(id);
    }
    if let Some(cb) = callback {
        CALLS.with(|c| {
            c.borrow_mut().get_or_insert_with(HashMap::new).insert(id, cb.clone());
        });
    }
    let (fresh, finished) = LIST.with(|l| {
        let mut l = l.borrow_mut();
        let at = l.iter().position(|d| d.live && d.id == id);
        let before = at.map(|i| l[i].state);
        let named = at.is_some_and(|i| !l[i].name.is_empty());
        let private = private || at.is_some_and(|i| l[i].private);
        let entry = Item { id, name: name.clone(), path, url, got: item.received_bytes(), total: item.total_bytes(), speed: item.current_speed(), state, when: store::now(), live: true, private };
        match at {
            Some(i) => {
                let when = l[i].when;
                l[i] = Item { when, ..entry };
            }
            None => l.insert(0, entry),
        }
        (!named && !name.is_empty(), before.is_some_and(|b| b != DONE) && state == DONE)
    });
    if state != GOING && state != PAUSED {
        CALLS.with(|c| {
            if let Some(map) = c.borrow_mut().as_mut() {
                map.remove(&id);
            }
        });
    }
    if fresh && state == GOING {
        overlay::offer(&format!("Downloading {name}"), "Show", Cmd::Downloads);
    } else if finished {
        overlay::offer(&format!("Downloaded {name}"), "Open", Cmd::OpenDownload(id));
    }
    if fresh || state != GOING {
        save();
    }
    panel::redraw_page(10);
}

fn call(id: u32, f: impl FnOnce(&DownloadItemCallback)) {
    CALLS.with(|c| {
        if let Some(cb) = c.borrow().as_ref().and_then(|m| m.get(&id)) {
            f(cb);
        }
    });
}

fn find(id: u32, index: usize) -> Option<Item> {
    LIST.with(|l| {
        let l = l.borrow();
        if id != 0 { l.iter().find(|d| d.live && d.id == id).cloned() } else { l.get(index).cloned() }
    })
}

pub fn cancel(index: usize) {
    if let Some(d) = find(0, index).filter(|d| d.live) {
        call(d.id, |cb| cb.cancel());
    }
}

pub fn toggle(index: usize) {
    if let Some(d) = find(0, index).filter(|d| d.live) {
        call(d.id, |cb| if d.state == PAUSED { cb.resume() } else { cb.pause() });
    }
}

fn launch(target: &str, select: bool) {
    use std::os::windows::process::CommandExt;
    let mut cmd = std::process::Command::new("explorer.exe");
    if select {
        cmd.raw_arg(format!("/select,\"{target}\""));
    } else {
        cmd.raw_arg(format!("\"{target}\""));
    }
    let _ = cmd.spawn();
}

pub fn open_id(id: u32) {
    if let Some(d) = find(id, 0) {
        open_item(&d);
    }
}

pub fn open(index: usize) {
    if let Some(d) = find(0, index) {
        open_item(&d);
    }
}

fn open_item(d: &Item) {
    if Path::new(&d.path).exists() {
        launch(&d.path, false);
    } else {
        overlay::toast("That file is gone. It was moved or deleted.");
    }
}

pub fn reveal(index: usize) {
    match find(0, index) {
        Some(d) if Path::new(&d.path).exists() => launch(&d.path, true),
        Some(_) => overlay::toast("That file is gone. It was moved or deleted."),
        None => {}
    }
}

pub fn show_folder() {
    launch(&folder(), false);
}

pub fn remove(index: usize) {
    LIST.with(|l| {
        let mut l = l.borrow_mut();
        if index < l.len() && !(l[index].live && matches!(l[index].state, GOING | PAUSED)) {
            l.remove(index);
        }
    });
    save();
}

pub fn clear() {
    LIST.with(|l| l.borrow_mut().retain(|d| d.live && matches!(d.state, GOING | PAUSED)));
    save();
    let _ = std::fs::remove_file(file().with_added_extension("bad"));
}

pub fn forget_private() {
    LIST.with(|l| l.borrow_mut().retain(|d| !d.private));
}

pub fn size(bytes: i64) -> String {
    let b = bytes.max(0) as f64;
    if b >= 1024.0 * 1024.0 * 1024.0 {
        format!("{:.1} GB", b / 1024.0 / 1024.0 / 1024.0)
    } else if b >= 1024.0 * 1024.0 {
        format!("{:.1} MB", b / 1024.0 / 1024.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{b:.0} B")
    }
}

fn offset() -> i64 {
    use windows_sys::Win32::System::Time::{GetTimeZoneInformation, TIME_ZONE_INFORMATION};
    let mut tz: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    let kind = unsafe { GetTimeZoneInformation(&mut tz) };
    let bias = tz.Bias + if kind == 2 { tz.DaylightBias } else if kind == 1 { tz.StandardBias } else { 0 };
    -(bias as i64) * 60
}

fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719468;
    let era = z.div_euclid(146097);
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + if m <= 2 { 1 } else { 0 }, m, d)
}

pub fn day_of(at: u64) -> i64 {
    (at as i64 + offset()).div_euclid(86400)
}

pub fn day_start(day: i64) -> u64 {
    (day * 86400 - offset()).max(0) as u64
}

pub fn day_name(day: i64) -> String {
    let today = day_of(store::now());
    if day == today {
        return "Today".to_string();
    }
    if day == today - 1 {
        return "Yesterday".to_string();
    }
    const DAYS: [&str; 7] = ["Thursday", "Friday", "Saturday", "Sunday", "Monday", "Tuesday", "Wednesday"];
    const MONTHS: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];
    let (y, m, d) = civil(day);
    let (ty, _, _) = civil(today);
    let name = DAYS[day.rem_euclid(7) as usize];
    if y == ty { format!("{name}, {d} {}", MONTHS[m as usize - 1]) } else { format!("{d} {} {y}", MONTHS[m as usize - 1]) }
}

pub fn clock(at: u64) -> String {
    let secs = (at as i64 + offset()).rem_euclid(86400);
    format!("{:02}:{:02}", secs / 3600, secs % 3600 / 60)
}
