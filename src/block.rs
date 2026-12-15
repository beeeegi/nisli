use adblock::Engine;
use adblock::lists::{FilterSet, ParseOptions, RuleTypes};
use adblock::request::Request;
use std::fs;
use std::path::Path;
use std::sync::RwLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

const LISTS: &[(&str, &str)] = &[
    ("easylist.txt", "https://easylist.to/easylist/easylist.txt"),
    ("easyprivacy.txt", "https://easylist.to/easylist/easyprivacy.txt"),
];
const WEEK: Duration = Duration::from_secs(7 * 24 * 3600);

static ENGINE: RwLock<Option<Engine>> = RwLock::new(None);
static ON: AtomicBool = AtomicBool::new(true);
static COUNT: AtomicU64 = AtomicU64::new(0);
static SPARED: RwLock<Vec<String>> = RwLock::new(Vec::new());

pub fn spare(hosts: Vec<String>) {
    if let Ok(mut list) = SPARED.write() {
        *list = hosts;
    }
}

pub fn spared(host: &str) -> bool {
    SPARED.read().is_ok_and(|list| list.iter().any(|h| h == host))
}

pub fn start(root: String) {
    std::thread::spawn(move || load(&root));
}

fn fetch(url: &str) -> Option<String> {
    ureq::get(url).call().ok()?.body_mut().read_to_string().ok()
}

fn load(root: &str) {
    let dir = Path::new(root).join("filters");
    let _ = fs::create_dir_all(&dir);
    let mut set = FilterSet::new(false);
    let mut any = false;
    for (name, url) in LISTS {
        let path = dir.join(name);
        let fresh = fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < WEEK);
        if !fresh {
            if let Some(text) = fetch(url).filter(|t| t.len() > 20_000) {
                let _ = crate::store::save(&path, text.as_bytes());
            }
        }
        if let Ok(text) = fs::read_to_string(&path) {
            set.add_filter_list(text, ParseOptions { rule_types: RuleTypes::NetworkOnly, ..Default::default() });
            any = true;
        }
    }
    if any {
        let engine = Engine::new_with_filter_set(set);
        if let Ok(mut slot) = ENGINE.write() {
            *slot = Some(engine);
        }
    }
}

pub fn blocked(url: &str, source: &str, kind: &str) -> bool {
    if !ON.load(Ordering::Relaxed) || !url.starts_with("http") {
        return false;
    }
    let Ok(guard) = ENGINE.read() else {
        return false;
    };
    let Some(engine) = guard.as_ref() else {
        return false;
    };
    let source = if source.starts_with("http") { source } else { url };
    if spared(&crate::store::host(source)) {
        return false;
    }
    let Ok(request) = Request::new(url, source, kind, "GET") else {
        return false;
    };
    let verdict = engine.check_network_request(&request);
    let hit = verdict.filter.is_some() && (verdict.exception.is_none() || verdict.important);
    if hit {
        COUNT.fetch_add(1, Ordering::Relaxed);
    }
    hit
}

pub fn toggle() -> bool {
    !ON.fetch_xor(true, Ordering::Relaxed)
}

pub fn enabled() -> bool {
    ON.load(Ordering::Relaxed)
}

pub fn count() -> u64 {
    COUNT.load(Ordering::Relaxed)
}
