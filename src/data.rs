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

pub fn history_sources() -> Vec<(usize, &'static str)> {
    browsers().iter().enumerate().filter(|(_, s)| history_path(s).is_some()).map(|(i, s)| (i, s.name)).collect()
}

fn history_path(source: &Source) -> Option<PathBuf> {
    ["History", "places.sqlite"].iter().map(|n| source.home.join(n)).find(|p| p.exists())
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
        .chain(firefox())
        .filter(|s| s.home.join("Bookmarks").exists() || s.home.join("Extensions").exists() || s.home.join("History").exists() || s.home.join("places.sqlite").exists())
        .collect()
}

fn firefox() -> Option<Source> {
    let profiles = Path::new(&std::env::var("APPDATA").unwrap_or_default()).join("Mozilla").join("Firefox").join("Profiles");
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(profiles).ok()?.flatten().map(|e| e.path()).filter(|p| p.join("places.sqlite").exists()).collect();
    dirs.sort_by_key(|p| std::cmp::Reverse(std::fs::metadata(p.join("places.sqlite")).and_then(|m| m.modified()).ok()));
    dirs.into_iter().next().map(|home| Source { name: "Firefox", home })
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
    let mut skipped = 0;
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
            if stack.len() < 16 {
                stack.push((pending.take(), Vec::new()));
            } else {
                pending = None;
                skipped += 1;
            }
            at = start + 3;
        } else if rest.starts_with("</dl") {
            if skipped > 0 {
                skipped -= 1;
            } else if stack.len() > 1 {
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
    let Some(source) = found().get(index).and_then(|f| browsers().into_iter().find(|s| s.name == f.0)) else {
        return;
    };
    let found = std::fs::read_to_string(source.home.join("Bookmarks")).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()).map(|v| store::from_chromium(&v)).unwrap_or_default();
    took(found, source.name);
}

const WEBKIT_EPOCH: i64 = 11_644_473_600;

fn copy_db(from: &Path, name: &str) -> Result<PathBuf, String> {
    let dir = std::env::temp_dir().join(format!("nisli-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let target = dir.join(name);
    std::fs::copy(from, &target).map_err(|_| "locked".to_string())?;
    for suffix in ["-wal", "-shm", "-journal"] {
        let side = PathBuf::from(format!("{}{suffix}", from.display()));
        if side.exists() {
            let _ = std::fs::copy(&side, dir.join(format!("{name}{suffix}")));
        }
    }
    Ok(target)
}

fn title_or_url(title: Option<String>, url: &str) -> String {
    title.filter(|t| !t.trim().is_empty()).unwrap_or_else(|| store::host(url))
}

fn read_chromium(db: &Path) -> Result<Vec<store::Import>, rusqlite::Error> {
    let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut urls = conn.prepare("SELECT id, url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 AND visit_count > 0 ORDER BY last_visit_time DESC LIMIT 30000")?;
    let mut visits = conn.prepare("SELECT visit_time FROM visits WHERE url = ?1 ORDER BY visit_time DESC LIMIT 30")?;
    let rows: Vec<(i64, String, Option<String>, i64, i64)> = urls.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.flatten().collect();
    let mut out = Vec::with_capacity(rows.len());
    for (id, url, title, count, last) in rows {
        if !url.starts_with("http") {
            continue;
        }
        let secs = |t: i64| ((t / 1_000_000) - WEBKIT_EPOCH).max(0) as u64;
        let times: Vec<u64> = visits.query_map([id], |r| r.get::<_, i64>(0)).map(|it| it.flatten().map(secs).collect()).unwrap_or_default();
        let last = secs(last);
        let title = title_or_url(title, &url);
        out.push(store::Import { url, title, count: count.max(1) as u32, last, times: if times.is_empty() { vec![last] } else { times } });
    }
    Ok(out)
}

fn read_firefox(db: &Path) -> Result<Vec<store::Import>, rusqlite::Error> {
    let conn = rusqlite::Connection::open_with_flags(db, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut urls = conn.prepare("SELECT id, url, title, visit_count, last_visit_date FROM moz_places WHERE visit_count > 0 AND url LIKE 'http%' AND last_visit_date IS NOT NULL ORDER BY last_visit_date DESC LIMIT 30000")?;
    let mut visits = conn.prepare("SELECT visit_date FROM moz_historyvisits WHERE place_id = ?1 ORDER BY visit_date DESC LIMIT 30")?;
    let rows: Vec<(i64, String, Option<String>, i64, i64)> = urls.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.flatten().collect();
    let mut out = Vec::with_capacity(rows.len());
    for (id, url, title, count, last) in rows {
        let secs = |t: i64| (t / 1_000_000).max(0) as u64;
        let times: Vec<u64> = visits.query_map([id], |r| r.get::<_, i64>(0)).map(|it| it.flatten().map(secs).collect()).unwrap_or_default();
        let last = secs(last);
        let title = title_or_url(title, &url);
        out.push(store::Import { url, title, count: count.max(1) as u32, last, times: if times.is_empty() { vec![last] } else { times } });
    }
    Ok(out)
}

pub fn history_from_browser(index: usize) {
    let Some(source) = browsers().into_iter().nth(index) else {
        return;
    };
    let Some(path) = history_path(&source) else {
        return overlay::toast(&format!("No history found in {}", source.name));
    };
    let name = path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let copy = match copy_db(&path, &name) {
        Ok(c) => c,
        Err(_) => return overlay::toast(&format!("Close {} first, it keeps its history locked while it runs", source.name)),
    };
    let result = if name == "places.sqlite" { read_firefox(&copy) } else { read_chromium(&copy) };
    if let Some(dir) = copy.parent() {
        let _ = std::fs::remove_dir_all(dir);
    }
    match result {
        Ok(list) if list.is_empty() => overlay::toast(&format!("{} has no history to bring over", source.name)),
        Ok(list) => {
            let total = list.len();
            let added = store::import_visits(list);
            shell::refresh_all();
            overlay::toast(&if added == 0 { format!("All {total} pages from {} were already here", source.name) } else { format!("{added} pages added from {}", source.name) });
        }
        Err(e) => overlay::toast(&format!("Could not read the history of {}: {e}", source.name)),
    }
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
        _ if rows.first().and_then(|r| r.get(1)).is_some_and(|c| c.contains("://")) => (1, 2, 3, 0),
        _ => return overlay::toast("That CSV has no url, username and password columns"),
    };
    let list: Vec<(String, String, String)> = rows
        .iter()
        .skip(skip)
        .filter_map(|r| {
            let host = vault::key_of(r.get(url)?.trim());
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
    let Some(source) = found().get(index).and_then(|f| browsers().into_iter().find(|s| s.name == f.0)) else {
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
        9 => history_from_browser(index),
        10 => crate::cmd::run(crate::cmd::Cmd::Rewind),
        11 => crate::cmd::run(crate::cmd::Cmd::RewindClear),
        _ => exts_from_browser(index),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("nisli-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn chromium_history_is_read() {
        let dir = scratch("chromium");
        let db = dir.join("History");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE urls(id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR, visit_count INTEGER, typed_count INTEGER, last_visit_time INTEGER, hidden INTEGER);
             CREATE TABLE visits(id INTEGER PRIMARY KEY, url INTEGER, visit_time INTEGER);
             INSERT INTO urls VALUES (1,'https://example.com/a','Example A',3,0,13441769230891385,0);
             INSERT INTO urls VALUES (2,'https://hidden.example/','Hidden',1,0,13441769230891385,1);
             INSERT INTO urls VALUES (3,'chrome://settings/','Settings',1,0,13441769230891385,0);
             INSERT INTO urls VALUES (4,'https://notitle.example/','',2,0,13441769140000000,0);
             INSERT INTO visits VALUES (1,1,13441769230891385);
             INSERT INTO visits VALUES (2,1,13441768782777317);",
        )
        .unwrap();
        drop(conn);
        let copy = copy_db(&db, "History").unwrap();
        let list = read_chromium(&copy).unwrap();
        assert_eq!(list.len(), 2);
        let a = list.iter().find(|i| i.url == "https://example.com/a").unwrap();
        assert_eq!(a.title, "Example A");
        assert_eq!(a.count, 3);
        assert_eq!(a.last, 1797295630);
        assert_eq!(a.times.len(), 2);
        let b = list.iter().find(|i| i.url == "https://notitle.example/").unwrap();
        assert_eq!(b.title, "notitle.example");
        assert_eq!(b.times, vec![b.last]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn firefox_history_is_read() {
        let dir = scratch("firefox");
        let db = dir.join("places.sqlite");
        let conn = rusqlite::Connection::open(&db).unwrap();
        conn.execute_batch(
            "CREATE TABLE moz_places(id INTEGER PRIMARY KEY, url LONGVARCHAR, title LONGVARCHAR, visit_count INTEGER, last_visit_date INTEGER);
             CREATE TABLE moz_historyvisits(id INTEGER PRIMARY KEY, place_id INTEGER, visit_date INTEGER);
             INSERT INTO moz_places VALUES (1,'https://mozilla.org/','Mozilla',5,1797295630000000);
             INSERT INTO moz_places VALUES (2,'place:sort=8','Query',1,1797295630000000);
             INSERT INTO moz_places VALUES (3,'https://never.example/','Never',0,NULL);
             INSERT INTO moz_historyvisits VALUES (1,1,1797295630000000);
             INSERT INTO moz_historyvisits VALUES (2,1,1797290000000000);",
        )
        .unwrap();
        drop(conn);
        let copy = copy_db(&db, "places.sqlite").unwrap();
        let list = read_firefox(&copy).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].url, "https://mozilla.org/");
        assert_eq!(list[0].last, 1797295630);
        assert_eq!(list[0].times.len(), 2);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn locked_file_reports_locked() {
        let missing = scratch("missing").join("nope");
        assert_eq!(copy_db(&missing, "x").unwrap_err(), "locked");
    }
}
