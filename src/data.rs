use crate::store::Mark;
use crate::{exts, overlay, shell, store, vault};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_OVERWRITEPROMPT, OFN_PATHMUSTEXIST, OPENFILENAMEW};

pub struct Source {
    pub name: &'static str,
    home: PathBuf,
}

thread_local! {
    static FOUND: std::cell::RefCell<Option<Vec<(&'static str, bool, bool)>>> = const { std::cell::RefCell::new(None) };
}

pub fn found() -> Vec<(&'static str, bool, bool)> {
    if let Some(list) = FOUND.with(|f| f.borrow().clone()) {
        return list;
    }
    let list: Vec<(&'static str, bool, bool)> = browsers().iter().map(|s| (s.name, s.home.join("Bookmarks").exists(), s.home.join("Extensions").exists())).collect();
    FOUND.with(|f| *f.borrow_mut() = Some(list.clone()));
    list
}

pub fn browsers() -> Vec<Source> {
    let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
    let roaming = std::env::var("APPDATA").unwrap_or_default();
    let spots: [(&str, PathBuf); 6] = [
        ("Opera GX", Path::new(&roaming).join("Opera Software").join("Opera GX Stable")),
        ("Opera", Path::new(&roaming).join("Opera Software").join("Opera Stable")),
        ("Chrome", Path::new(&local).join("Google").join("Chrome").join("User Data").join("Default")),
        ("Edge", Path::new(&local).join("Microsoft").join("Edge").join("User Data").join("Default")),
        ("Brave", Path::new(&local).join("BraveSoftware").join("Brave-Browser").join("User Data").join("Default")),
        ("Vivaldi", Path::new(&local).join("Vivaldi").join("User Data").join("Default")),
    ];
    spots
        .into_iter()
        .map(|(name, home)| {
            let inner = home.join("Default");
            let home = if inner.join("Bookmarks").exists() || inner.join("Extensions").exists() { inner } else { home };
            Source { name, home }
        })
        .filter(|s| s.home.join("Bookmarks").exists() || s.home.join("Extensions").exists())
        .collect()
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn pick(save: bool, title: &str, kind: &str, pattern: &str, name: &str, ext: &str) -> Option<PathBuf> {
    let mut file = [0u16; 1024];
    for (i, unit) in name.encode_utf16().take(1000).enumerate() {
        file[i] = unit;
    }
    let filter: Vec<u16> = format!("{kind}\0{pattern}\0All files\0*.*\0\0").encode_utf16().collect();
    let (title, ext) = (wide(title), wide(ext));
    let mut ask: OPENFILENAMEW = unsafe { std::mem::zeroed() };
    ask.lStructSize = std::mem::size_of::<OPENFILENAMEW>() as u32;
    ask.hwndOwner = shell::window();
    ask.lpstrFilter = filter.as_ptr();
    ask.lpstrFile = file.as_mut_ptr();
    ask.nMaxFile = file.len() as u32;
    ask.lpstrTitle = title.as_ptr();
    ask.lpstrDefExt = ext.as_ptr();
    ask.Flags = OFN_NOCHANGEDIR | OFN_HIDEREADONLY | if save { OFN_OVERWRITEPROMPT | OFN_PATHMUSTEXIST } else { OFN_FILEMUSTEXIST | OFN_PATHMUSTEXIST };
    let ok = unsafe { if save { GetSaveFileNameW(&mut ask) } else { GetOpenFileNameW(&mut ask) } };
    if ok == 0 {
        return None;
    }
    let len = file.iter().position(|c| *c == 0).unwrap_or(0);
    (len > 0).then(|| PathBuf::from(String::from_utf16_lossy(&file[..len])))
}

fn plain(text: &str) -> String {
    text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

fn safe(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn from_html(text: &str) -> Vec<Mark> {
    let lower = text.to_ascii_lowercase();
    let mut stack: Vec<(Option<String>, Vec<Mark>)> = vec![(None, Vec::new())];
    let mut pending: Option<String> = None;
    let mut at = 0;
    while let Some(found) = lower[at..].find('<') {
        let start = at + found;
        let rest = &lower[start..];
        if rest.starts_with("<h3") {
            let open = rest.find('>').map(|i| start + i + 1).unwrap_or(text.len());
            let close = lower[open..].find("</h3").map(|i| open + i).unwrap_or(text.len());
            pending = Some(plain(text[open..close].trim()));
            at = close;
        } else if rest.starts_with("<dl") {
            stack.push((pending.take(), Vec::new()));
            at = start + 3;
        } else if rest.starts_with("</dl") {
            if stack.len() > 1 {
                let (name, kids) = stack.pop().unwrap_or((None, Vec::new()));
                let top = stack.last_mut().map(|s| &mut s.1);
                if let Some(top) = top {
                    match name {
                        Some(name) if !kids.is_empty() => top.push(Mark { name, url: String::new(), kids }),
                        Some(_) => {}
                        None => top.extend(kids),
                    }
                }
            }
            at = start + 4;
        } else if rest.starts_with("<a ") {
            let open = rest.find('>').map(|i| start + i + 1).unwrap_or(text.len());
            let close = lower[open..].find("</a").map(|i| open + i).unwrap_or(text.len());
            let tag = &text[start..open];
            let low = &lower[start..open];
            let url = low.find("href=\"").map(|i| i + 6).and_then(|from| tag[from..].find('"').map(|to| plain(&tag[from..from + to]))).unwrap_or_default();
            if url.starts_with("http") {
                let name = plain(text[open..close].trim());
                if let Some(top) = stack.last_mut() {
                    top.1.push(Mark { name: if name.is_empty() { store::host(&url) } else { name }, url, kids: Vec::new() });
                }
            }
            at = close;
        } else {
            at = start + 1;
        }
    }
    let mut out = Vec::new();
    while let Some((name, kids)) = stack.pop() {
        match name {
            Some(name) if !kids.is_empty() => out.insert(0, Mark { name, url: String::new(), kids }),
            Some(_) => {}
            None => {
                let mut kids = kids;
                kids.extend(out);
                out = kids;
            }
        }
    }
    let known = ["bookmarks bar", "bookmarks toolbar", "bookmarks", "favorites bar", "speed dial"];
    if out.len() == 1 && out[0].url.is_empty() && known.contains(&out[0].name.to_lowercase().as_str()) {
        return out.remove(0).kids;
    }
    out
}

fn to_html(marks: &[Mark], depth: usize, out: &mut String) {
    let pad = "    ".repeat(depth);
    for mark in marks {
        if mark.url.is_empty() {
            out.push_str(&format!("{pad}<DT><H3>{}</H3>\n{pad}<DL><p>\n", safe(&mark.name)));
            to_html(&mark.kids, depth + 1, out);
            out.push_str(&format!("{pad}</DL><p>\n"));
        } else {
            out.push_str(&format!("{pad}<DT><A HREF=\"{}\">{}</A>\n", safe(&mark.url), safe(&store::label(mark))));
        }
    }
}

fn count(marks: &[Mark]) -> usize {
    marks.iter().map(|m| if m.url.is_empty() { count(&m.kids) } else { 1 }).sum()
}

pub fn marks_total() -> usize {
    count(&store::marks())
}

fn took(found: Vec<Mark>, from: &str) {
    if found.is_empty() {
        return overlay::toast(&format!("No bookmarks found in {from}"));
    }
    let added = store::merge(found);
    shell::refetch_icons();
    shell::refresh_all();
    overlay::toast(&if added == 0 { format!("Everything in {from} was already here") } else { format!("{added} {} added from {from}", if added == 1 { "bookmark" } else { "bookmarks" }) });
}

pub fn marks_from_browser(index: usize) {
    let Some(source) = browsers().into_iter().nth(index) else {
        return;
    };
    let found = std::fs::read_to_string(source.home.join("Bookmarks")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| store::from_chromium(&v)).unwrap_or_default();
    took(found, source.name);
}

pub fn marks_from_file(path: &Path) {
    let Ok(bytes) = std::fs::read(path) else {
        return overlay::toast("That file could not be read");
    };
    let text = String::from_utf8_lossy(&bytes);
    let found = if text.trim_start().starts_with('{') { serde_json::from_str::<Value>(&text).map(|v| store::from_chromium(&v)).unwrap_or_default() } else { from_html(&text) };
    took(found, "that file");
}

pub fn marks_to_file(path: &Path) {
    let marks = store::marks();
    let mut out = String::from("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n<TITLE>Bookmarks</TITLE>\n<H1>Bookmarks</H1>\n<DL><p>\n");
    to_html(&marks, 1, &mut out);
    out.push_str("</DL><p>\n");
    overlay::toast(&match std::fs::write(path, out) {
        Ok(()) => format!("{} bookmarks exported", count(&marks)),
        Err(_) => "That file could not be written".to_string(),
    });
}

pub fn csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut cell = String::new();
    let mut quoted = false;
    let mut chars = text.trim_start_matches('\u{feff}').chars().peekable();
    while let Some(c) = chars.next() {
        match (c, quoted) {
            ('"', true) if chars.peek() == Some(&'"') => {
                cell.push('"');
                chars.next();
            }
            ('"', _) => quoted = !quoted,
            (',', false) => row.push(std::mem::take(&mut cell)),
            ('\r', false) => {}
            ('\n', false) => {
                row.push(std::mem::take(&mut cell));
                rows.push(std::mem::take(&mut row));
            }
            _ => cell.push(c),
        }
    }
    if !cell.is_empty() || !row.is_empty() {
        row.push(cell);
        rows.push(row);
    }
    rows
}

pub fn quote(text: &str) -> String {
    if text.contains([',', '"', '\n', '\r']) { format!("\"{}\"", text.replace('"', "\"\"")) } else { text.to_string() }
}

pub fn passwords_from_file(path: &Path) {
    let Ok(bytes) = std::fs::read(path) else {
        return overlay::toast("That file could not be read");
    };
    let rows = csv(&String::from_utf8_lossy(&bytes));
    let head: Vec<String> = rows.first().map(|r| r.iter().map(|c| c.trim().to_lowercase()).collect()).unwrap_or_default();
    let col = |names: &[&str]| head.iter().position(|h| names.contains(&h.as_str()));
    let (url, user, pass, skip) = match (col(&["url", "login_uri", "website"]), col(&["username", "login_username", "user"]), col(&["password", "login_password"])) {
        (Some(url), Some(user), Some(pass)) => (url, user, pass, 1),
        _ => (1, 2, 3, 0),
    };
    let list: Vec<(String, String, String)> = rows
        .iter()
        .skip(skip)
        .filter_map(|r| {
            let host = store::host(r.get(url)?.trim());
            let pass = r.get(pass)?.clone();
            (!host.is_empty() && !pass.is_empty()).then(|| (host, r.get(user).cloned().unwrap_or_default(), pass))
        })
        .collect();
    if list.is_empty() {
        return overlay::toast("No passwords found in that file");
    }
    vault::import(list);
}

pub fn passwords_to_file(path: &Path) {
    vault::export(path.to_path_buf());
}

fn rows_of(dir: &Path) -> Vec<(String, String, bool)> {
    exts::scan(dir).into_iter().map(|e| (e.id, e.name, e.store)).collect()
}

fn fetch(list: Vec<(String, String, bool)>, from: &str) {
    if list.is_empty() {
        return overlay::toast(&format!("No extensions found in {from}"));
    }
    let have: Vec<String> = exts::live().into_iter().map(|e| e.id).collect();
    let names: Vec<String> = exts::live().into_iter().map(|e| e.name.to_lowercase()).collect();
    let mut opened = 0;
    for (id, name, known) in list {
        if have.contains(&id) || names.contains(&name.to_lowercase()) {
            continue;
        }
        let url = if known {
            format!("https://chromewebstore.google.com/detail/{id}")
        } else {
            format!("https://chromewebstore.google.com/search/{}", name.replace(' ', "%20"))
        };
        shell::open_asleep(&url, &format!("Add {name}"));
        opened += 1;
    }
    overlay::toast(&if opened == 0 {
        format!("Every extension in {from} is already here")
    } else {
        format!("{opened} store {} opened as sleeping tabs. Open each one and press Add.", if opened == 1 { "page" } else { "pages" })
    });
}

pub fn exts_from_browser(index: usize) {
    let Some(source) = browsers().into_iter().nth(index) else {
        return;
    };
    fetch(rows_of(&source.home.join("Extensions")), source.name);
}

pub fn exts_from_file(path: &Path) {
    let list = std::fs::read_to_string(path)
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| v.get("extensions").and_then(Value::as_array).cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|e| {
            let id = e.get("id")?.as_str()?.to_string();
            let fine = id.len() == 32 && id.chars().all(|c| ('a'..='p').contains(&c));
            fine.then(|| (id, e.get("name").and_then(Value::as_str).unwrap_or("extension").to_string(), e.get("store").and_then(Value::as_bool).unwrap_or(true)))
        })
        .collect();
    fetch(list, "that file");
}

pub fn exts_to_file(path: &Path) {
    let disk = exts::list(store::root());
    let list: Vec<Value> = exts::live()
        .into_iter()
        .map(|e| {
            let known = disk.iter().find(|d| d.id == e.id).is_none_or(|d| d.store);
            json!({ "id": e.id, "name": e.name, "store": known, "url": format!("https://chromewebstore.google.com/detail/{}", e.id) })
        })
        .collect();
    let total = list.len();
    let text = serde_json::to_string_pretty(&json!({ "extensions": list })).unwrap_or_default();
    overlay::toast(&match std::fs::write(path, text) {
        Ok(()) => format!("{total} {} listed in that file", if total == 1 { "extension" } else { "extensions" }),
        Err(_) => "That file could not be written".to_string(),
    });
}

pub fn run(what: u8, index: usize) {
    match what {
        0 => marks_from_browser(index),
        1 => {
            if let Some(path) = pick(false, "Import bookmarks", "Bookmark files", "*.html;*.htm;*.json;Bookmarks", "", "html") {
                marks_from_file(&path);
            }
        }
        2 => {
            if let Some(path) = pick(true, "Export bookmarks", "Bookmark file", "*.html", "nisli-bookmarks.html", "html") {
                marks_to_file(&path);
            }
        }
        3 => {
            if let Some(path) = pick(false, "Import passwords", "CSV files", "*.csv", "", "csv") {
                passwords_from_file(&path);
            }
        }
        4 => {
            if vault::hosts().is_empty() {
                return overlay::toast("The vault is empty");
            }
            if let Some(path) = pick(true, "Export passwords", "CSV file", "*.csv", "nisli-passwords.csv", "csv") {
                passwords_to_file(&path);
            }
        }
        5 => {
            if let Some(path) = pick(true, "Export the extension list", "Extension list", "*.json", "nisli-extensions.json", "json") {
                exts_to_file(&path);
            }
        }
        6 => {
            if let Some(path) = pick(false, "Import an extension list", "Extension list", "*.json", "", "json") {
                exts_from_file(&path);
            }
        }
        _ => exts_from_browser(index),
    }
}
