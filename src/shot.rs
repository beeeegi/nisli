use crate::{engine, overlay, store};
use cef::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::atomic::{AtomicI32, Ordering};

static NEXT: AtomicI32 = AtomicI32::new(2_100_000_001);

thread_local! {
    static PENDING: RefCell<HashMap<i32, (String, Option<Registration>)>> = RefCell::new(HashMap::new());
    static FINISHED: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

pub fn take(host: &BrowserHost, page_url: &str) {
    let done: Vec<i32> = FINISHED.with(|f| std::mem::take(&mut *f.borrow_mut()));
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        for id in done {
            p.remove(&id);
        }
    });
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if id > 2_147_000_000 {
        NEXT.store(2_100_000_001, Ordering::Relaxed);
    }
    let mut observer = engine::shot_watch(id);
    let registration = host.add_dev_tools_message_observer(Some(&mut observer));
    PENDING.with(|p| p.borrow_mut().insert(id, (store::host(page_url), registration)));
    let message = json!({ "id": id, "method": "Page.captureScreenshot", "params": { "format": "png", "fromSurface": true } });
    host.send_dev_tools_message(Some(message.to_string().as_bytes()));
}

pub fn deliver(id: i32, ok: bool, raw: &str) {
    FINISHED.with(|f| f.borrow_mut().push(id));
    let host = PENDING.with(|p| p.borrow().get(&id).map(|e| e.0.clone())).unwrap_or_default();
    let bytes = ok.then(|| serde_json::from_str::<serde_json::Value>(raw).ok()).flatten().and_then(|v| v.get("data").and_then(|d| d.as_str()).and_then(decode));
    let Some(bytes) = bytes else {
        return overlay::toast("The screenshot did not work on this page");
    };
    let dir = std::path::Path::new(&std::env::var("USERPROFILE").unwrap_or_default()).join("Pictures").join("Nisli");
    let _ = std::fs::create_dir_all(&dir);
    let name = format!("{}-{}.png", if host.is_empty() { "page".to_string() } else { host.replace(['/', ':', '\\'], "-") }, store::now());
    let path = dir.join(name);
    overlay::toast(&match std::fs::write(&path, bytes) {
        Ok(()) => format!("Saved to Pictures\\Nisli\\{}", path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()),
        Err(_) => "The screenshot could not be saved".to_string(),
    });
}

pub fn decode(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() * 3 / 4);
    let (mut buf, mut bits) = (0u32, 0u32);
    for c in text.bytes() {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' => continue,
            _ => return None,
        } as u32;
        buf = (buf << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
            buf &= (1 << bits) - 1;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    #[test]
    fn base64_decodes() {
        assert_eq!(super::decode("TmlzbGk=").unwrap(), b"Nisli");
        assert_eq!(super::decode("iVBORw0KGgo=").unwrap()[..4], [0x89, 0x50, 0x4E, 0x47]);
        assert!(super::decode("a$b").is_none());
    }
}
