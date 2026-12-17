use crate::cmd::Cmd;
use crate::{overlay, store};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::time::{Duration, Instant};

const IDLE: u8 = 0;
const BUSY: u8 = 1;
const READY: u8 = 2;
const TOLD: u8 = 3;

static STATE: AtomicU8 = AtomicU8::new(IDLE);
static LOUD: AtomicBool = AtomicBool::new(false);
static RESTART: AtomicBool = AtomicBool::new(false);
static NEWS: Mutex<Option<String>> = Mutex::new(None);
static LAST: Mutex<Option<Instant>> = Mutex::new(None);
static ROOT: Mutex<String> = Mutex::new(String::new());

const DEFAULT_FEED: &str = "https://github.com/beeeegi/nisli/releases/latest/download/latest.json";

pub fn feed() -> String {
    store::setting("update_feed").and_then(|v| v.as_str().map(str::to_string)).filter(|v| !v.is_empty()).unwrap_or_else(|| DEFAULT_FEED.to_string())
}

fn auto() -> bool {
    store::setting("auto_update").and_then(|v| v.as_bool()).unwrap_or(true)
}

fn home() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

pub fn start(root: &str) {
    if let Ok(mut r) = ROOT.lock() {
        *r = root.to_string();
    }
    if let Some(dir) = home() {
        std::thread::spawn(move || {
            sweep(&dir);
            sweep(&dir.join("locales"));
        });
    }
}

fn sweep(dir: &Path) {
    let Ok(list) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in list.filter_map(Result::ok) {
        let path = entry.path();
        if entry.file_type().is_ok_and(|t| t.is_file()) && path.extension().is_some_and(|e| e == "old") && path.with_extension("").exists() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

pub fn tick() {
    match STATE.load(Ordering::Relaxed) {
        READY => {
            STATE.store(TOLD, Ordering::Relaxed);
            let version = NEWS.lock().ok().and_then(|n| n.clone()).unwrap_or_default();
            overlay::offer(&format!("Nisli {version} is ready"), "Restart", Cmd::Update);
        }
        IDLE if auto() && !feed().is_empty() => {
            let due = LAST.lock().ok().map(|l| l.is_none_or(|t| t.elapsed() > Duration::from_secs(6 * 3600))).unwrap_or(false);
            if due {
                check(false);
            }
        }
        _ => {}
    }
    if let Some(text) = LOUD_TEXT.lock().ok().and_then(|mut t| t.take()) {
        overlay::toast(&text);
    }
}

static LOUD_TEXT: Mutex<Option<String>> = Mutex::new(None);

fn say(text: &str) {
    if LOUD.load(Ordering::Relaxed) {
        if let Ok(mut t) = LOUD_TEXT.lock() {
            *t = Some(text.to_string());
        }
    }
}

pub fn check(loud: bool) {
    if loud && STATE.load(Ordering::Relaxed) == TOLD {
        STATE.store(READY, Ordering::Relaxed);
        return;
    }
    if STATE.compare_exchange(IDLE, BUSY, Ordering::Relaxed, Ordering::Relaxed).is_err() {
        if loud {
            overlay::toast("Already checking for updates");
        }
        return;
    }
    LOUD.store(loud, Ordering::Relaxed);
    if let Ok(mut l) = LAST.lock() {
        *l = Some(Instant::now());
    }
    let url = feed();
    if url.is_empty() {
        STATE.store(IDLE, Ordering::Relaxed);
        if loud {
            overlay::toast("No update source is set");
        }
        return;
    }
    if loud {
        overlay::toast("Checking for updates");
    }
    let root = ROOT.lock().map(|r| r.clone()).unwrap_or_default();
    std::thread::spawn(move || {
        let next = match fetch(&url, &root) {
            Ok(Some(version)) => {
                if let Ok(mut n) = NEWS.lock() {
                    *n = Some(version);
                }
                READY
            }
            Ok(None) => {
                say("Nisli is up to date");
                IDLE
            }
            Err(e) => {
                say(&format!("Update failed: {e}"));
                IDLE
            }
        };
        STATE.store(next, Ordering::Relaxed);
    });
}

fn newer(theirs: &str, ours: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> { v.trim_start_matches('v').split(['.', '-', '+']).take(3).map(|p| p.parse().unwrap_or(0)).collect() };
    parse(theirs) > parse(ours)
}

fn fetch(url: &str, root: &str) -> Result<Option<String>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(!(cfg!(debug_assertions) && std::env::var_os("NISLI_UPDATE_HTTP").is_some()))
        .timeout_resolve(Some(Duration::from_secs(30)))
        .timeout_connect(Some(Duration::from_secs(30)))
        .timeout_per_read(Some(Duration::from_secs(60)))
        .build()
        .into();
    let text = agent.get(url).call().map_err(|e| e.to_string())?.body_mut().read_to_string().map_err(|e| e.to_string())?;
    let info: serde_json::Value = serde_json::from_str(&text).map_err(|_| "bad update feed".to_string())?;
    let version = info.get("version").and_then(|v| v.as_str()).ok_or("feed has no version")?.to_string();
    if !newer(&version, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let link = info.get("url").and_then(|v| v.as_str()).ok_or("feed has no url")?;
    let want = info.get("sha256").and_then(|v| v.as_str()).ok_or("feed has no sha256")?.to_lowercase();
    let link = if link.contains("://") { link.to_string() } else { format!("{}/{}", url.rsplit_once('/').map(|p| p.0).unwrap_or(url), link) };
    let base = Path::new(root).join("update");
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).map_err(|e| e.to_string())?;
    let zip = base.join("package.zip");
    let mut body = agent.get(&link).call().map_err(|e| e.to_string())?;
    let bytes = body.body_mut().with_config().limit(1 << 31).read_to_vec().map_err(|e| e.to_string())?;
    if sha256(&bytes)? != want {
        return Err("download did not match its checksum".into());
    }
    std::fs::write(&zip, &bytes).map_err(|e| e.to_string())?;
    let unpacked = base.join("files");
    std::fs::create_dir_all(&unpacked).map_err(|e| e.to_string())?;
    let status = std::process::Command::new("tar")
        .arg("-xf")
        .arg(&zip)
        .arg("-C")
        .arg(&unpacked)
        .creation_flags(0x0800_0000)
        .status()
        .map_err(|e| e.to_string())?;
    if !status.success() {
        return Err("could not unpack the update".into());
    }
    let inner = if unpacked.join("nisli.exe").exists() {
        unpacked
    } else {
        std::fs::read_dir(&unpacked)
            .map_err(|e| e.to_string())?
            .filter_map(Result::ok)
            .map(|e| e.path())
            .find(|p| p.join("nisli.exe").exists())
            .ok_or("update has no nisli.exe")?
    };
    std::fs::write(base.join("ready"), inner.to_string_lossy().as_bytes()).map_err(|e| e.to_string())?;
    Ok(Some(version))
}

use std::os::windows::process::CommandExt;

fn sha256(data: &[u8]) -> Result<String, String> {
    use windows_sys::Win32::Security::Cryptography::{BCRYPT_SHA256_ALG_HANDLE, BCryptHash};
    let mut out = [0u8; 32];
    let status = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, data.as_ptr(), data.len() as u32, out.as_mut_ptr(), 32) };
    if status != 0 {
        return Err("hashing failed".into());
    }
    Ok(out.iter().map(|b| format!("{b:02x}")).collect())
}

fn place(from: &Path, to: &Path, moved: &mut Vec<(Option<PathBuf>, PathBuf)>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(from)?.filter_map(Result::ok) {
        let src = entry.path();
        let dst = to.join(entry.file_name());
        if src.is_dir() {
            std::fs::create_dir_all(&dst)?;
            place(&src, &dst, moved)?;
            continue;
        }
        if dst.exists() {
            let old = PathBuf::from(format!("{}.old", dst.display()));
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&dst, &old)?;
            moved.push((Some(old), dst.clone()));
        } else {
            moved.push((None, dst.clone()));
        }
        if std::fs::rename(&src, &dst).is_err() {
            std::fs::copy(&src, &dst)?;
        }
    }
    Ok(())
}

pub fn apply() {
    let root = ROOT.lock().map(|r| r.clone()).unwrap_or_default();
    let base = Path::new(&root).join("update");
    let Some(dir) = std::fs::read_to_string(base.join("ready")).ok().map(PathBuf::from) else {
        return overlay::toast("No update is waiting");
    };
    let Some(home) = home() else {
        return;
    };
    let mut moved = Vec::new();
    if let Err(e) = place(&dir, &home, &mut moved) {
        for (old, dst) in moved.into_iter().rev() {
            let _ = std::fs::remove_file(&dst);
            if let Some(old) = old {
                let _ = std::fs::rename(&old, &dst);
            }
        }
        let _ = std::fs::remove_dir_all(&base);
        STATE.store(IDLE, Ordering::Relaxed);
        return overlay::toast(&format!("Update failed: {e}"));
    }
    let _ = std::fs::remove_dir_all(&base);
    RESTART.store(true, Ordering::Relaxed);
    crate::shell::quit_all();
}

pub fn relaunch() {
    if !RESTART.load(Ordering::Relaxed) {
        return;
    }
    if let Ok(exe) = std::env::current_exe() {
        let _ = std::process::Command::new(exe).spawn();
    }
}
