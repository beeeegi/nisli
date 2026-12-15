use serde_json::Value;
use std::cell::RefCell;
use std::fs;
use std::path::Path;

pub struct Ext {
    pub id: String,
    pub name: String,
    pub popup: Option<String>,
    pub store: bool,
}

#[derive(Clone)]
pub struct Live {
    pub id: String,
    pub name: String,
    pub on: bool,
    pub popup: Option<String>,
}

thread_local! {
    static LIVE: RefCell<Option<Vec<Live>>> = const { RefCell::new(None) };
}

pub fn learn(rows: Vec<(String, String, bool)>) {
    let disk = list(crate::store::root());
    let mut out: Vec<Live> = rows
        .into_iter()
        .map(|(id, name, on)| {
            let popup = disk.iter().find(|e| e.id == id).and_then(|e| e.popup.clone());
            Live { id, name, on, popup }
        })
        .collect();
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    LIVE.with(|l| *l.borrow_mut() = Some(out));
}

pub fn live() -> Vec<Live> {
    if let Some(list) = LIVE.with(|l| l.borrow().clone()) {
        return list;
    }
    list(crate::store::root()).into_iter().map(|e| Live { id: e.id, name: e.name, on: true, popup: e.popup }).collect()
}

pub fn flip(index: usize) -> Option<(String, bool)> {
    let mut rows = live();
    let row = rows.get_mut(index)?;
    row.on = !row.on;
    let out = (row.id.clone(), row.on);
    LIVE.with(|l| *l.borrow_mut() = Some(rows));
    Some(out)
}

fn read(path: &Path) -> Option<Value> {
    let text = fs::read_to_string(path).ok()?;
    serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()
}

fn name(dir: &Path, manifest: &Value) -> Option<String> {
    let raw = manifest.get("name")?.as_str()?;
    let Some(key) = raw.strip_prefix("__MSG_").and_then(|k| k.strip_suffix("__")) else {
        return Some(raw.to_string());
    };
    let locale = manifest.get("default_locale").and_then(Value::as_str).unwrap_or("en");
    let messages = read(&dir.join("_locales").join(locale).join("messages.json"))?;
    messages
        .as_object()?
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(key))
        .and_then(|(_, v)| v.get("message")?.as_str().map(str::to_string))
}

pub fn list(root: &str) -> Vec<Ext> {
    scan(&Path::new(root).join("Default").join("Extensions"))
}

pub fn scan(dir: &Path) -> Vec<Ext> {
    let mut out = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let id = entry.file_name().to_string_lossy().to_string();
        let Ok(versions) = fs::read_dir(entry.path()) else {
            continue;
        };
        let mut versions: Vec<_> = versions.flatten().map(|v| v.path()).filter(|p| p.is_dir()).collect();
        versions.sort_by_key(|p| {
            let n = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            let (v, k) = n.rsplit_once('_').unwrap_or((n, "0"));
            (v.split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>(), k.parse::<u64>().unwrap_or(0))
        });
        let Some(dir) = versions.pop() else {
            continue;
        };
        let Some(manifest) = read(&dir.join("manifest.json")) else {
            continue;
        };
        if manifest.get("theme").is_some() {
            continue;
        }
        let Some(name) = name(&dir, &manifest) else {
            continue;
        };
        let popup = ["action", "browser_action"]
            .iter()
            .find_map(|k| manifest.get(k)?.get("default_popup")?.as_str())
            .map(|p| format!("chrome-extension://{id}/{}", p.trim_start_matches('/')));
        if id.len() != 32 || !id.chars().all(|c| ('a'..='p').contains(&c)) {
            continue;
        }
        let store = manifest.get("update_url").and_then(Value::as_str).is_some_and(|u| u.contains("clients2.google.com"));
        out.push(Ext { id, name, popup, store });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}
