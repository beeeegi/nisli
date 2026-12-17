use crate::paint;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static ROOT: OnceLock<String> = OnceLock::new();

#[derive(Clone)]
pub struct Mark {
    pub name: String,
    pub url: String,
    pub kids: Vec<Mark>,
}

struct Visit {
    url: String,
    title: String,
    count: u32,
    last: u64,
    times: Vec<u64>,
}

pub struct Import {
    pub url: String,
    pub title: String,
    pub count: u32,
    pub last: u64,
    pub times: Vec<u64>,
}

pub struct Seen {
    pub title: String,
    pub url: String,
    pub when: u64,
    pub count: u32,
}

pub fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

thread_local! {
    static SETTINGS: RefCell<Value> = const { RefCell::new(Value::Null) };
    static MARKS: RefCell<Vec<Mark>> = const { RefCell::new(Vec::new()) };
    static VISITS: RefCell<Vec<Visit>> = const { RefCell::new(Vec::new()) };
    static DIRTY: Cell<bool> = const { Cell::new(false) };
}

pub fn root() -> &'static str {
    ROOT.get().map(String::as_str).unwrap_or("")
}

pub fn key(text: &str) -> u64 {
    let mut key: u64 = 14695981039346656037;
    for b in text.bytes() {
        key = (key ^ b as u64).wrapping_mul(1099511628211);
    }
    key.max(1)
}

pub fn host(url: &str) -> String {
    let rest = url.split("://").nth(1);
    let host = rest.unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("");
    let host = if rest.is_some() { host.rsplit('@').next().unwrap_or("") } else { host };
    host.trim_start_matches("www.").to_string()
}

pub fn host_key(host: &str) -> u64 {
    key(&format!("host:{host}"))
}

fn file(name: &str) -> PathBuf {
    Path::new(root()).join(name)
}

pub fn data_file(name: &str) -> PathBuf {
    file(name)
}

fn read(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

pub fn load(path: &Path) -> io::Result<Value> {
    let found = fs::read_to_string(path).and_then(|text| serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(io::Error::from));
    if found.as_ref().is_err_and(|e| e.kind() != io::ErrorKind::NotFound) {
        let _ = fs::rename(path, path.with_added_extension("bad"));
    }
    found
}

pub fn save(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let tmp = path.with_added_extension("tmp");
    let mut out = fs::File::create(&tmp)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    fs::rename(tmp, path)
}

pub fn init(root: &str) {
    let _ = ROOT.set(root.to_string());
    let _ = fs::create_dir_all(file("icons"));
    let settings = load(&file("settings.json")).ok().filter(Value::is_object).unwrap_or_else(|| json!({}));
    if let Some(name) = settings.get("theme").and_then(Value::as_str) {
        paint::set_theme(name);
    }
    if let Some(amount) = settings.get("mist").and_then(Value::as_f64) {
        paint::set_mist(amount as f32);
    }
    paint::tempo(settings.get("mist_fps").and_then(Value::as_u64).unwrap_or(30), settings.get("mist_away").and_then(Value::as_u64).unwrap_or(0));
    if let Some(color) = settings.get("accent").and_then(Value::as_str) {
        paint::set_accent(paint::hex(color));
    }
    if let Some(list) = settings.get("shield_off").and_then(Value::as_array) {
        crate::block::spare(list.iter().filter_map(|h| h.as_str().map(str::to_string)).collect());
    }
    crate::block::set(settings.get("shield").and_then(Value::as_bool).unwrap_or(true));
    if let Some(pace) = settings.get("pace").and_then(Value::as_f64) {
        paint::set_pace(pace as f32);
    }
    SETTINGS.with(|s| *s.borrow_mut() = settings);
    let marks = match load(&file("bookmarks.json")) {
        Ok(saved) => parse(&saved),
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let found = import();
            if !found.is_empty() {
                write_marks(&found);
            }
            found
        }
        Err(_) => Vec::new(),
    };
    MARKS.with(|m| *m.borrow_mut() = marks);
    let visits = load(&file("history.json"))
        .ok()
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
        .iter()
        .filter_map(|v| {
            Some(Visit {
                url: v.get("url")?.as_str()?.to_string(),
                title: v.get("title")?.as_str()?.to_string(),
                count: v.get("count")?.as_u64()? as u32,
                last: v.get("last").and_then(|t| t.as_u64()).unwrap_or(0),
                times: v
                    .get("times")
                    .and_then(|t| t.as_array())
                    .map(|a| a.iter().filter_map(|x| x.as_u64()).collect())
                    .unwrap_or_else(|| v.get("last").and_then(|t| t.as_u64()).filter(|t| *t > 0).into_iter().collect()),
            })
        })
        .collect();
    VISITS.with(|h| *h.borrow_mut() = visits);
    prune_icons();
}

fn prune_icons() {
    fn hosts(marks: &[Mark], keep: &mut std::collections::HashSet<u64>) {
        for mark in marks {
            if mark.url.is_empty() {
                hosts(&mark.kids, keep);
            } else {
                keep.insert(host_key(&host(&mark.url)));
            }
        }
    }
    let mut keep = std::collections::HashSet::new();
    MARKS.with(|m| hosts(&m.borrow(), &mut keep));
    VISITS.with(|h| keep.extend(h.borrow().iter().map(|v| host_key(&host(&v.url)))));
    keep.extend(crate::shell::ENGINE_HOSTS.iter().map(|h| host_key(h)));
    keep.extend(crate::shell::shortcuts().iter().map(|s| host_key(&host(&s.2))));
    let dir = file("icons");
    std::thread::spawn(move || {
        let Ok(list) = fs::read_dir(dir) else {
            return;
        };
        for entry in list.flatten() {
            let key = entry.file_name().to_str().and_then(|n| n.strip_suffix(".bin")).and_then(|n| u64::from_str_radix(n, 16).ok());
            let old = entry.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age.as_secs() > 90 * 86400);
            if old && key.is_some_and(|k| !keep.contains(&k)) {
                let _ = fs::remove_file(entry.path());
            }
        }
    });
}

fn parse(value: &Value) -> Vec<Mark> {
    value
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|v| {
                    let name = v.get("name")?.as_str()?.to_string();
                    let url = v.get("url").and_then(Value::as_str).unwrap_or("").to_string();
                    let kids = v.get("kids").map(parse).unwrap_or_default();
                    (!url.is_empty() || !kids.is_empty()).then_some(Mark { name, url, kids })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn dump(marks: &[Mark]) -> Value {
    Value::Array(marks.iter().map(|m| json!({ "name": m.name, "url": m.url, "kids": dump(&m.kids) })).collect())
}

fn write_marks(marks: &[Mark]) {
    let _ = save(&file("bookmarks.json"), serde_json::to_string_pretty(&dump(marks)).unwrap_or_default().as_bytes());
}

pub fn from_chromium(doc: &Value) -> Vec<Mark> {
    fn walk(node: &Value, depth: u32) -> Vec<Mark> {
        node.get("children")
            .and_then(Value::as_array)
            .map(|kids| {
                kids.iter()
                    .filter_map(|k| {
                        let name = k.get("name").and_then(Value::as_str).unwrap_or("").to_string();
                        match k.get("type").and_then(Value::as_str)? {
                            "url" => {
                                let url = k.get("url")?.as_str()?.to_string();
                                url.starts_with("http").then_some(Mark { name, url, kids: Vec::new() })
                            }
                            "folder" if depth < 3 => {
                                let kids = walk(k, depth + 1);
                                (!kids.is_empty()).then_some(Mark { name, url: String::new(), kids })
                            }
                            _ => None,
                        }
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
    let roots = doc.get("roots");
    let mut out = roots.and_then(|r| r.get("bookmark_bar")).map(|bar| walk(bar, 0)).unwrap_or_default();
    let other = roots.and_then(|r| r.get("other")).map(|node| walk(node, 1)).unwrap_or_default();
    if !other.is_empty() {
        out.push(Mark { name: "Other bookmarks".to_string(), url: String::new(), kids: other });
    }
    out
}

fn import() -> Vec<Mark> {
    let Ok(roaming) = std::env::var("APPDATA") else {
        return Vec::new();
    };
    let home = Path::new(&roaming).join("Opera Software").join("Opera GX Stable");
    [home.join("Default").join("Bookmarks"), home.join("Bookmarks")].iter().find_map(|source| read(source).map(|doc| from_chromium(&doc))).unwrap_or_default()
}

pub fn merge(found: Vec<Mark>) -> usize {
    fn seen(list: &[Mark], out: &mut std::collections::HashSet<String>) {
        for mark in list {
            if mark.url.is_empty() {
                seen(&mark.kids, out);
            } else {
                out.insert(mark.url.clone());
            }
        }
    }
    fn fold(into: &mut Vec<Mark>, found: Vec<Mark>, known: &mut std::collections::HashSet<String>) -> usize {
        let mut added = 0;
        for mark in found {
            if !mark.url.is_empty() {
                if known.insert(mark.url.clone()) {
                    into.push(mark);
                    added += 1;
                }
                continue;
            }
            match into.iter_mut().find(|m| m.url.is_empty() && m.name == mark.name) {
                Some(same) => added += fold(&mut same.kids, mark.kids, known),
                None => {
                    let mut kids = Vec::new();
                    let fresh = fold(&mut kids, mark.kids, known);
                    if fresh > 0 {
                        into.push(Mark { name: mark.name, url: String::new(), kids });
                        added += fresh;
                    }
                }
            }
        }
        added
    }
    MARKS.with(|m| {
        let mut m = m.borrow_mut();
        let mut known = std::collections::HashSet::new();
        seen(&m, &mut known);
        let added = fold(&mut m, found, &mut known);
        if added > 0 {
            write_marks(&m);
        }
        added
    })
}

pub fn move_mark(index: usize, by: i32) {
    MARKS.with(|m| {
        let mut m = m.borrow_mut();
        let to = index as i32 + by;
        if index < m.len() && to >= 0 && (to as usize) < m.len() {
            m.swap(index, to as usize);
            write_marks(&m);
        }
    });
}

pub fn edit_mark(index: Option<usize>, name: &str, url: &str) -> bool {
    let name = name.trim();
    let mut url = url.trim().to_string();
    MARKS.with(|m| {
        let mut m = m.borrow_mut();
        let folder = index.and_then(|i| m.get(i)).is_some_and(|k| k.url.is_empty());
        if !folder {
            if url.is_empty() {
                return false;
            }
            if !url.contains("://") {
                url = format!("https://{url}");
            }
        }
        let name = if name.is_empty() && folder { host(&url) } else { name.to_string() };
        match index {
            Some(i) => {
                let Some(mark) = m.get_mut(i) else {
                    return false;
                };
                mark.name = name;
                if !folder {
                    mark.url = url;
                }
            }
            None => m.push(Mark { name, url, kids: Vec::new() }),
        }
        write_marks(&m);
        true
    })
}

pub fn shift_tile(url: &str, by: i32) {
    let hidden = hidden_tiles();
    MARKS.with(|m| {
        let mut m = m.borrow_mut();
        let Some(from) = m.iter().position(|k| k.url == url) else {
            return;
        };
        let fits = |k: &Mark| !k.url.is_empty() && !hidden.contains(&k.url);
        let to = if by < 0 { (0..from).rev().find(|i| fits(&m[*i])) } else { (from + 1..m.len()).find(|i| fits(&m[*i])) };
        if let Some(to) = to {
            m.swap(from, to);
            write_marks(&m);
        }
    });
}

pub fn hidden_tiles() -> Vec<String> {
    setting("home_hide").and_then(|v| v.as_array().map(|list| list.iter().filter_map(|u| u.as_str().map(str::to_string)).collect())).unwrap_or_default()
}

pub fn hide_tile(url: &str) {
    let mut list = hidden_tiles();
    if !list.iter().any(|u| u == url) {
        list.push(url.to_string());
        set_setting("home_hide", json!(list));
    }
}

pub fn tiles() -> Vec<Mark> {
    if setting("home_tiles").and_then(|v| v.as_bool()) == Some(false) {
        return Vec::new();
    }
    let most = setting("home_count").and_then(|v| v.as_u64()).unwrap_or(8) as usize;
    let hidden = hidden_tiles();
    marks().into_iter().filter(|m| !m.url.is_empty() && !hidden.contains(&m.url)).take(most).collect()
}

pub fn setting(key: &str) -> Option<Value> {
    SETTINGS.with(|s| s.borrow().get(key).cloned())
}

pub fn set_setting(key: &str, value: Value) {
    SETTINGS.with(|s| {
        let mut s = s.borrow_mut();
        if s.get(key) == Some(&value) {
            return;
        }
        if let Some(map) = s.as_object_mut() {
            map.insert(key.to_string(), value);
        }
        let _ = save(&file("settings.json"), serde_json::to_string_pretty(&*s).unwrap_or_default().as_bytes());
    });
}

pub fn limit() -> u32 {
    setting("limit_mb").and_then(|v| v.as_u64()).unwrap_or(0) as u32
}

pub fn label(mark: &Mark) -> String {
    if !mark.name.is_empty() {
        return mark.name.clone();
    }
    let name = host(&mark.url);
    let known = [
        ("youtube.com", "YouTube"),
        ("github.com", "GitHub"),
        ("linkedin.com", "LinkedIn"),
        ("paypal.com", "PayPal"),
        ("steamcommunity.com", "Steam Community"),
        ("store.steampowered.com", "Steam"),
        ("myanimelist.net", "MyAnimeList"),
        ("mail.google.com", "Gmail"),
        ("x.com", "X"),
        ("chatgpt.com", "ChatGPT"),
        ("tiktok.com", "TikTok"),
    ];
    if let Some((_, pretty)) = known.iter().find(|(h, _)| *h == name) {
        return pretty.to_string();
    }
    let parts: Vec<&str> = name.split('.').collect();
    let short = ["co", "com", "org", "net", "gov", "ac", "edu"];
    let word = match parts.len() {
        0 | 1 => name.as_str(),
        n if n > 2 && short.contains(&parts[n - 2]) => parts[n - 3],
        n => parts[n - 2],
    };
    let mut letters = word.chars();
    match letters.next() {
        Some(first) => first.to_uppercase().collect::<String>() + letters.as_str(),
        None => name,
    }
}

pub fn marks() -> Vec<Mark> {
    MARKS.with(|m| m.borrow().clone())
}

pub fn is_marked(url: &str) -> bool {
    fn has(list: &[Mark], url: &str) -> bool {
        list.iter().any(|k| k.url == url || has(&k.kids, url))
    }
    !url.is_empty() && MARKS.with(|m| has(&m.borrow(), url))
}

pub fn toggle_mark(name: &str, url: &str) -> Option<bool> {
    fn drop_url(list: &mut Vec<Mark>, url: &str) -> bool {
        if let Some(i) = list.iter().position(|k| k.url == url) {
            list.remove(i);
            return true;
        }
        let Some(i) = list.iter_mut().position(|k| drop_url(&mut k.kids, url)) else {
            return false;
        };
        if list[i].kids.is_empty() {
            list.remove(i);
        }
        true
    }
    if url.is_empty() {
        return None;
    }
    MARKS.with(|m| {
        let mut m = m.borrow_mut();
        let added = !drop_url(&mut m, url);
        if added {
            m.push(Mark { name: name.to_string(), url: url.to_string(), kids: Vec::new() });
        }
        write_marks(&m);
        Some(added)
    })
}

pub fn remove_mark(index: usize) {
    MARKS.with(|m| {
        let mut m = m.borrow_mut();
        if index < m.len() {
            m.remove(index);
            write_marks(&m);
        }
    });
}

pub fn visit(url: &str, title: &str) {
    if !url.starts_with("http") || title.is_empty() {
        return;
    }
    VISITS.with(|h| {
        let mut h = h.borrow_mut();
        match h.iter_mut().find(|v| v.url == url) {
            Some(v) => {
                let t = now();
                v.title = title.to_string();
                match v.times.last_mut() {
                    Some(prev) if t.saturating_sub(*prev) < 600 => *prev = t,
                    _ => {
                        v.count += 1;
                        v.times.push(t);
                        if v.times.len() > 60 {
                            v.times.remove(0);
                        }
                    }
                }
                v.last = t;
            }
            None => h.push(Visit { url: url.to_string(), title: title.to_string(), count: 1, last: now(), times: vec![now()] }),
        }
        if h.len() > 60000 {
            h.sort_by(|a, b| b.last.cmp(&a.last));
            h.truncate(50000);
        }
    });
    DIRTY.set(true);
}

pub fn import_visits(list: Vec<Import>) -> usize {
    let added = VISITS.with(|h| {
        let mut h = h.borrow_mut();
        let mut index: std::collections::HashMap<String, usize> = h.iter().enumerate().map(|(i, v)| (v.url.clone(), i)).collect();
        let mut added = 0;
        for item in list {
            match index.get(&item.url) {
                Some(&i) => {
                    let v = &mut h[i];
                    let mut times = std::mem::take(&mut v.times);
                    times.extend(item.times);
                    times.sort_unstable();
                    times.dedup();
                    if times.len() > 60 {
                        times.drain(..times.len() - 60);
                    }
                    v.times = times;
                    v.count = v.count.max(item.count);
                    if item.last > v.last {
                        v.last = item.last;
                        v.title = item.title;
                    }
                }
                None => {
                    let mut times = item.times;
                    times.sort_unstable();
                    times.dedup();
                    if times.len() > 60 {
                        times.drain(..times.len() - 60);
                    }
                    index.insert(item.url.clone(), h.len());
                    h.push(Visit { url: item.url, title: item.title, count: item.count, last: item.last, times });
                    added += 1;
                }
            }
        }
        added
    });
    save_visits();
    added
}

pub fn save_visits() {
    DIRTY.set(false);
    let list = VISITS.with(|h| {
        Value::Array(h.borrow().iter().map(|v| json!({ "url": v.url, "title": v.title, "count": v.count, "last": v.last, "times": v.times })).collect())
    });
    let _ = save(&file("history.json"), list.to_string().as_bytes());
}

pub fn flush_visits() {
    if DIRTY.get() {
        save_visits();
    }
}

fn matches(v: &Visit, query: &str, site: &str) -> bool {
    (site.is_empty() || host(&v.url) == site) && (query.is_empty() || v.url.to_lowercase().contains(query) || v.title.to_lowercase().contains(query))
}

pub fn history(query: &str, from: u64, to: u64, site: &str) -> (Vec<Seen>, usize) {
    let query = query.trim().to_lowercase();
    VISITS.with(|h| {
        let h = h.borrow();
        let mut out = Vec::new();
        for v in h.iter().filter(|v| matches(v, &query, site)) {
            if v.times.is_empty() {
                if from == 0 {
                    out.push(Seen { title: v.title.clone(), url: v.url.clone(), when: 0, count: v.count });
                }
                continue;
            }
            for &t in v.times.iter().filter(|t| **t >= from && **t < to) {
                out.push(Seen { title: v.title.clone(), url: v.url.clone(), when: t, count: v.count });
            }
        }
        out.sort_by(|a, b| b.when.cmp(&a.when).then(b.count.cmp(&a.count)));
        (out, h.len())
    })
}

pub fn forget_shown(query: &str, from: u64, to: u64, site: &str) -> usize {
    let query = query.trim().to_lowercase();
    let mut gone = 0;
    VISITS.with(|h| {
        let mut h = h.borrow_mut();
        for v in h.iter_mut().filter(|v| matches(v, &query, site)) {
            let before = v.times.len();
            if v.times.is_empty() && from == 0 {
                v.count = 0;
                gone += 1;
                continue;
            }
            v.times.retain(|t| *t < from || *t >= to);
            gone += before - v.times.len();
            if v.times.is_empty() {
                v.count = 0;
            }
        }
        h.retain(|v| v.count > 0);
    });
    save_visits();
    let _ = fs::remove_file(file("history.json").with_added_extension("bad"));
    gone
}

pub fn forget(url: &str) {
    VISITS.with(|h| h.borrow_mut().retain(|v| v.url != url));
    save_visits();
    let _ = fs::remove_file(file("history.json").with_added_extension("bad"));
}

pub fn forget_all() {
    VISITS.with(|h| h.borrow_mut().clear());
    save_visits();
    let _ = fs::remove_file(file("history.json").with_added_extension("bad"));
}

pub fn recall(query: &str, most: usize) -> Vec<(String, String)> {
    VISITS.with(|h| {
        let h = h.borrow();
        let mut found: Vec<&Visit> =
            h.iter().filter(|v| v.url.to_lowercase().contains(query) || v.title.to_lowercase().contains(query)).collect();
        found.sort_by(|a, b| b.count.cmp(&a.count).then(a.url.len().cmp(&b.url.len())));
        found.into_iter().take(most).map(|v| (v.title.clone(), v.url.clone())).collect()
    })
}

pub fn save_session(state: &Value) {
    let _ = save(&file("session.json"), state.to_string().as_bytes());
}

pub fn load_session() -> Option<Value> {
    load(&file("session.json")).ok()
}

fn icon_file(key: u64) -> PathBuf {
    file("icons").join(format!("{key:016x}.bin"))
}

pub fn save_icon(key: u64, w: u32, h: u32, rgba: &[u8]) {
    let mut bytes = Vec::with_capacity(rgba.len() + 8);
    bytes.extend_from_slice(&w.to_le_bytes());
    bytes.extend_from_slice(&h.to_le_bytes());
    bytes.extend_from_slice(rgba);
    let _ = fs::write(icon_file(key), bytes);
}

pub fn load_icon(key: u64) -> bool {
    if paint::has_icon(key) {
        return true;
    }
    let Ok(bytes) = fs::read(icon_file(key)) else {
        return false;
    };
    if bytes.len() < 8 {
        return false;
    }
    let w = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let h = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    if w == 0 || h == 0 || w > 512 || h > 512 || bytes.len() < 8 + (w * h * 4) as usize {
        return false;
    }
    paint::icon(key, w, h, bytes[8..].to_vec());
    true
}
