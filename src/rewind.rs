use crate::{engine, store};
use cef::*;
use serde_json::json;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::mpsc::{Sender, channel};

const KEEP: i64 = 4000;
const MIN_TEXT: usize = 200;
const GRAB: &str = "(function(){try{if(document.querySelector('input[type=password]'))return '';var t=(document.body&&document.body.innerText)||'';return t.replace(/\\s+/g,' ').slice(0,40000)}catch(e){return ''}})()";

static NEXT: AtomicI32 = AtomicI32::new(2_000_000_000);
static WRITER: OnceLock<Sender<Msg>> = OnceLock::new();

enum Msg {
    Page { url: String, title: String, text: String },
    Clear,
}

thread_local! {
    static PENDING: RefCell<HashMap<i32, Option<Registration>>> = RefCell::new(HashMap::new());
    static FINISHED: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
    static READER: RefCell<Option<rusqlite::Connection>> = const { RefCell::new(None) };
}

pub fn enabled() -> bool {
    store::setting("rewind").and_then(|v| v.as_bool()).unwrap_or(false)
}

pub fn toggle() -> bool {
    let on = !enabled();
    store::set_setting("rewind", json!(on));
    on
}

fn db_path() -> std::path::PathBuf {
    store::data_file("rewind.db")
}

fn skip(url: &str) -> bool {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return true;
    }
    let host = store::host(url).to_lowercase();
    host == "localhost"
        || host.starts_with("127.")
        || host.starts_with("192.168.")
        || host.starts_with("10.")
        || ["mail.", "accounts.", "login.", "auth.", "secure.", "id."].iter().any(|p| host.starts_with(p))
        || ["bank", "paypal", "wallet", "1password", "bitwarden", "lastpass"].iter().any(|p| host.contains(p))
}

pub fn capture(host: &BrowserHost, url: &str, title: &str) {
    if !enabled() || skip(url) {
        return;
    }
    let done: Vec<i32> = FINISHED.with(|f| std::mem::take(&mut *f.borrow_mut()));
    PENDING.with(|p| {
        let mut p = p.borrow_mut();
        for id in done {
            p.remove(&id);
        }
    });
    let id = NEXT.fetch_add(1, Ordering::Relaxed);
    if id > 2_100_000_000 {
        NEXT.store(2_000_000_000, Ordering::Relaxed);
    }
    let mut observer = engine::rewind_watch(id, url.to_string(), title.to_string());
    let registration = host.add_dev_tools_message_observer(Some(&mut observer));
    PENDING.with(|p| p.borrow_mut().insert(id, registration));
    let message = json!({ "id": id, "method": "Runtime.evaluate", "params": { "expression": GRAB, "returnByValue": true } });
    host.send_dev_tools_message(Some(message.to_string().as_bytes()));
}

pub fn deliver(id: i32, ok: bool, raw: &str, url: String, title: String) {
    FINISHED.with(|f| f.borrow_mut().push(id));
    if !ok {
        return;
    }
    let text = serde_json::from_str::<serde_json::Value>(raw).ok().and_then(|v| v.pointer("/result/value").and_then(|t| t.as_str()).map(str::to_string)).unwrap_or_default();
    if text.chars().count() < MIN_TEXT {
        return;
    }
    send(Msg::Page { url, title, text });
}

fn send(msg: Msg) {
    let tx = WRITER.get_or_init(|| {
        let (tx, rx) = channel::<Msg>();
        std::thread::spawn(move || {
            let Ok(conn) = open_writer() else { return };
            let mut since_trim = 0u32;
            for msg in rx {
                match msg {
                    Msg::Page { url, title, text } => {
                        let _ = write(&conn, &url, &title, &text);
                        since_trim += 1;
                        if since_trim >= 50 {
                            since_trim = 0;
                            let _ = trim(&conn);
                        }
                    }
                    Msg::Clear => {
                        let _ = conn.execute_batch("DELETE FROM pages; DELETE FROM body; VACUUM;");
                    }
                }
            }
        });
        tx
    });
    let _ = tx.send(msg);
}

fn open_writer() -> rusqlite::Result<rusqlite::Connection> {
    let conn = rusqlite::Connection::open(db_path())?;
    conn.execute_batch(
        "PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;
         CREATE TABLE IF NOT EXISTS pages(id INTEGER PRIMARY KEY, url TEXT UNIQUE NOT NULL, title TEXT NOT NULL, ts INTEGER NOT NULL);
         CREATE VIRTUAL TABLE IF NOT EXISTS body USING fts5(title, text, tokenize='unicode61 remove_diacritics 2');",
    )?;
    Ok(conn)
}

fn write(conn: &rusqlite::Connection, url: &str, title: &str, text: &str) -> rusqlite::Result<()> {
    let id: i64 = conn.query_row(
        "INSERT INTO pages(url,title,ts) VALUES(?1,?2,?3) ON CONFLICT(url) DO UPDATE SET title=excluded.title, ts=excluded.ts RETURNING id",
        rusqlite::params![url, title, store::now() as i64],
        |r| r.get(0),
    )?;
    conn.execute("DELETE FROM body WHERE rowid=?1", [id])?;
    conn.execute("INSERT INTO body(rowid,title,text) VALUES(?1,?2,?3)", rusqlite::params![id, title, text])?;
    Ok(())
}

fn trim(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    let count: i64 = conn.query_row("SELECT count(*) FROM pages", [], |r| r.get(0))?;
    if count > KEEP {
        conn.execute_batch(&format!(
            "DELETE FROM body WHERE rowid IN (SELECT id FROM pages ORDER BY ts ASC LIMIT {n}); DELETE FROM pages WHERE id IN (SELECT id FROM pages ORDER BY ts ASC LIMIT {n});",
            n = count - KEEP
        ))?;
    }
    Ok(())
}

pub fn clear() {
    if db_path().exists() {
        send(Msg::Clear);
    }
}

pub fn count() -> usize {
    with_reader(|c| c.query_row("SELECT count(*) FROM pages", [], |r| r.get::<_, i64>(0)).unwrap_or(0) as usize).unwrap_or(0)
}

fn with_reader<T>(f: impl FnOnce(&rusqlite::Connection) -> T) -> Option<T> {
    READER.with(|r| {
        let mut r = r.borrow_mut();
        if r.is_none() {
            let path = db_path();
            if !path.exists() {
                return None;
            }
            *r = rusqlite::Connection::open_with_flags(&path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY).ok();
        }
        r.as_ref().map(f)
    })
}

fn fts_query(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() >= 2)
        .take(8)
        .map(|w| format!("\"{}\"*", w.replace('"', "")))
        .collect();
    (!words.is_empty()).then(|| words.join(" "))
}

pub fn search(query: &str, limit: usize) -> Vec<(String, String, String)> {
    let Some(q) = fts_query(query) else {
        return Vec::new();
    };
    with_reader(|c| {
        let Ok(mut stmt) = c.prepare("SELECT p.title, p.url, snippet(body, 1, '', '', '…', 12) FROM body JOIN pages p ON p.id = body.rowid WHERE body MATCH ?1 ORDER BY rank LIMIT ?2") else {
            return Vec::new();
        };
        stmt.query_map(rusqlite::params![q, limit as i64], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
            .map(|rows| rows.flatten().collect())
            .unwrap_or_default()
    })
    .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn index_and_search() {
        let dir = std::env::temp_dir().join(format!("nisli-rewind-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let conn = rusqlite::Connection::open(dir.join("r.db")).unwrap();
        conn.execute_batch(
            "CREATE TABLE pages(id INTEGER PRIMARY KEY, url TEXT UNIQUE NOT NULL, title TEXT NOT NULL, ts INTEGER NOT NULL);
             CREATE VIRTUAL TABLE body USING fts5(title, text, tokenize='unicode61 remove_diacritics 2');",
        )
        .unwrap();
        write(&conn, "https://a.example/", "Tbilisi trip", "the best khachapuri in Tbilisi is near the old sulfur baths").unwrap();
        write(&conn, "https://b.example/", "Rust notes", "ownership and borrowing explained with khinkali").unwrap();
        write(&conn, "https://a.example/", "Tbilisi trip v2", "the best khachapuri in Tbilisi is near the old sulfur baths").unwrap();
        let count: i64 = conn.query_row("SELECT count(*) FROM pages", [], |r| r.get(0)).unwrap();
        assert_eq!(count, 2);
        let q = fts_query("khachapuri sulf").unwrap();
        let hits: Vec<(String, String)> = conn
            .prepare("SELECT p.title, p.url FROM body JOIN pages p ON p.id = body.rowid WHERE body MATCH ?1 ORDER BY rank")
            .unwrap()
            .query_map([q], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].0, "Tbilisi trip v2");
        assert!(fts_query("a").is_none());
        assert!(skip("https://mail.google.com/x"));
        assert!(skip("https://mybank.example/"));
        assert!(!skip("https://en.wikipedia.org/wiki/Tbilisi"));
        let _ = std::fs::remove_dir_all(dir);
    }
}
