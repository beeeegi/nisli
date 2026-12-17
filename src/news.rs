use crate::store;
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

const LOG: &str = include_str!("../CHANGELOG.md");
const VERSION: &str = env!("CARGO_PKG_VERSION");

static FRESH: AtomicBool = AtomicBool::new(false);
static SHOWN: AtomicBool = AtomicBool::new(false);

pub fn init() {
    let fresh = !store::data_file("session.json").exists() && !store::data_file("history.json").exists();
    FRESH.store(fresh, Ordering::Relaxed);
}

pub fn pending() -> Option<String> {
    if SHOWN.swap(true, Ordering::Relaxed) {
        return None;
    }
    let seen = store::setting("seen_version").and_then(|v| v.as_str().map(str::to_string));
    if seen.as_deref() == Some(VERSION) {
        return None;
    }
    store::set_setting("seen_version", json!(VERSION));
    if seen.is_none() && FRESH.load(Ordering::Relaxed) {
        return None;
    }
    let path = store::data_file("whats-new.html");
    std::fs::write(&path, page()).ok()?;
    let text = path.to_string_lossy().replace('\\', "/").replace(' ', "%20");
    Some(format!("file:///{}", text.trim_start_matches('/')))
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
}

fn page() -> String {
    let mut body = String::new();
    let mut open = false;
    let mut list = false;
    let mut shown = 0;
    for line in LOG.lines() {
        if let Some(head) = line.strip_prefix("## ") {
            if list {
                body.push_str("</ul>");
                list = false;
            }
            if open {
                body.push_str("</section>");
            }
            shown += 1;
            if shown > 3 {
                open = false;
                break;
            }
            let (version, title) = head.split_once(" - ").unwrap_or((head, ""));
            let now = if version == VERSION { " class=\"now\"" } else { "" };
            body.push_str(&format!("<section{now}><h2><span>{}</span>{}</h2>", escape(version), escape(title)));
            open = true;
        } else if let Some(item) = line.strip_prefix("- ") {
            if !list {
                body.push_str("<ul>");
                list = true;
            }
            body.push_str(&format!("<li>{}</li>", escape(item)));
        }
    }
    if list {
        body.push_str("</ul>");
    }
    if open {
        body.push_str("</section>");
    }
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>What's new in Nisli {VERSION}</title><style>\
html{{background:#0b1016}}body{{margin:0;min-height:100vh;color:#dfe6ee;font:15px/1.6 'Segoe UI Variable Text','Segoe UI',sans-serif;\
background:radial-gradient(60% 50% at 20% 0%,#1d2a3a 0%,transparent 70%),radial-gradient(50% 40% at 90% 100%,#2a2433 0%,transparent 70%),#0b1016}}\
main{{max-width:680px;margin:0 auto;padding:12vh 28px 10vh}}h1{{font-weight:300;font-size:34px;letter-spacing:.02em;margin:0 0 6px}}\
h1 b{{color:#f4c98e;font-weight:500}}p.sub{{margin:0 0 44px;color:#8b9aab}}section{{margin:0 0 38px;padding:0 0 0 22px;border-left:1px solid #26323f}}\
section.now{{border-left-color:#f4c98e}}h2{{font-size:17px;font-weight:500;margin:0 0 10px;color:#c6d1dd}}h2 span{{color:#f4c98e;margin-right:12px;font-variant-numeric:tabular-nums}}\
ul{{margin:0;padding:0;list-style:none}}li{{position:relative;padding:0 0 9px 18px;color:#aab7c5}}li:before{{content:'';position:absolute;left:0;top:.72em;width:6px;height:1px;background:#f4c98e}}\
</style></head><body><main><h1>nisli <b>{VERSION}</b></h1><p class=\"sub\">here is what changed since the last version.</p>{body}</main></body></html>"
    )
}
