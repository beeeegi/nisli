use crate::panel;
use crate::{overlay, shell, store};
use cef::{Browser, ImplBrowser, ImplBrowserHost, Registration};
use serde_json::{Map, Value, json};
use std::cell::RefCell;
use std::io::Write;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::LocalFree;
use windows_sys::Win32::Security::Cryptography::{BCRYPT_USE_SYSTEM_PREFERRED_RNG, BCryptGenRandom, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData};

enum Job {
    Fill(String),
    Save { host: String, user: String, pass: String },
    Import(Vec<(String, String, String)>),
    Export(PathBuf),
    Setup,
    Rekey,
}

struct State {
    job: Option<Job>,
    pin: String,
    first: Option<String>,
    note: String,
    old: Option<String>,
    watch: Vec<(i32, String)>,
    hooks: Vec<(i32, Registration)>,
    offer: Option<(String, String, String)>,
    hosts: Option<Vec<String>>,
}

thread_local! {
    static STATE: RefCell<State> = const {
        RefCell::new(State { job: None, pin: String::new(), first: None, note: String::new(), old: None, watch: Vec::new(), hooks: Vec::new(), offer: None, hosts: None })
    };
}

pub struct View {
    pub title: String,
    pub line: String,
    pub filled: usize,
    pub dots: usize,
    pub note: String,
}

fn file() -> PathBuf {
    PathBuf::from(store::root()).join("vault.bin")
}

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn crypt(data: &[u8], pin: Option<&str>, seal: bool) -> Option<Vec<u8>> {
    let salt: Vec<u8> = pin.map(|p| format!("nisli-vault:{p}").into_bytes()).unwrap_or_default();
    let input = CRYPT_INTEGER_BLOB { cbData: data.len() as u32, pbData: data.as_ptr() as *mut u8 };
    let entropy = CRYPT_INTEGER_BLOB { cbData: salt.len() as u32, pbData: salt.as_ptr() as *mut u8 };
    let extra: *const CRYPT_INTEGER_BLOB = if salt.is_empty() { std::ptr::null() } else { &entropy };
    let mut out = CRYPT_INTEGER_BLOB { cbData: 0, pbData: std::ptr::null_mut() };
    let ok = unsafe {
        if seal {
            CryptProtectData(&input, std::ptr::null(), extra, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        } else {
            CryptUnprotectData(&input, std::ptr::null_mut(), extra, std::ptr::null(), std::ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut out)
        }
    };
    if ok == 0 || out.pbData.is_null() {
        return None;
    }
    let bytes = unsafe { std::slice::from_raw_parts(out.pbData, out.cbData as usize) }.to_vec();
    unsafe { LocalFree(out.pbData.cast()) };
    Some(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len()).step_by(2).map(|i| u8::from_str_radix(text.get(i..i + 2)?, 16).ok()).collect()
}

fn read() -> Option<Map<String, Value>> {
    let raw = std::fs::read(file()).ok()?;
    let plain = crypt(&raw, None, false)?;
    serde_json::from_slice::<Value>(&plain).ok()?.as_object().cloned()
}

fn write(vault: &Map<String, Value>) -> bool {
    let plain = Value::Object(vault.clone()).to_string();
    let tmp = file().with_extension("bin.tmp");
    STATE.with(|s| s.borrow_mut().hosts = None);
    match crypt(plain.as_bytes(), None, true) {
        Some(sealed) => std::fs::File::create(&tmp).and_then(|mut f| f.write_all(&sealed).and_then(|_| f.sync_all())).and_then(|_| std::fs::rename(&tmp, file())).is_ok(),
        None => false,
    }
}

fn unlocks(vault: &Map<String, Value>, pin: &str) -> bool {
    vault.get("check").and_then(Value::as_str).and_then(unhex).and_then(|sealed| crypt(&sealed, Some(pin), false)).is_some_and(|plain| plain == b"nisli")
}

fn wait(vault: &Map<String, Value>) -> u64 {
    vault.get("locked_until").and_then(Value::as_u64).unwrap_or(0).saturating_sub(now())
}

pub fn key_of(url: &str) -> String {
    let host = store::host(url);
    if url.starts_with("http://") && !host.is_empty() { format!("http://{host}") } else { host }
}

fn here() -> String {
    shell::active_target().filter(|t| t.1.starts_with("http")).map(|t| key_of(&t.1)).unwrap_or_default()
}

pub fn hosts() -> Vec<String> {
    if let Some(list) = STATE.with(|s| s.borrow().hosts.clone()) {
        return list;
    }
    let mut list: Vec<String> = read().and_then(|v| v.get("sites").and_then(Value::as_object).map(|s| s.keys().cloned().collect())).unwrap_or_default();
    list.sort();
    STATE.with(|s| s.borrow_mut().hosts = Some(list.clone()));
    list
}

pub fn forget(host: &str) {
    if let Some(mut vault) = read() {
        if let Some(sites) = vault.get_mut("sites").and_then(Value::as_object_mut) {
            sites.remove(host);
        }
        write(&vault);
    }
}

fn begin(job: Job) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.job = Some(job);
        s.pin.clear();
        s.first = None;
        s.old = None;
        s.note.clear();
    });
    overlay::panel_open(panel::Kind::Vault);
}

pub fn exists() -> bool {
    file().exists()
}

pub fn import(list: Vec<(String, String, String)>) {
    begin(Job::Import(list));
}

pub fn export(path: PathBuf) {
    begin(Job::Export(path));
}

pub fn set_pin() {
    begin(if read().is_some() { Job::Rekey } else { Job::Setup });
}

const WATCH: &str = "(()=>{const had=Object.hasOwn(self,'nisli');self.nisli='@@';if(had)return;let last='';const send=()=>{const all=[...document.querySelectorAll('input[type=password]')];const p=all.find(e=>e.value&&e.offsetParent!==null)||all.find(e=>e.value);if(!p||p.value===last)return;last=p.value;const f=p.form||document;const c=[...f.querySelectorAll('input')].filter(e=>['text','email','tel',''].includes((e.getAttribute('type')||'').toLowerCase())&&e.value);const b=c.filter(e=>e.compareDocumentPosition(p)&4);const u=(b[b.length-1]||c[0]||{}).value||'';console.log(self.nisli+JSON.stringify({u,p:p.value,h:location.href}))};document.addEventListener('change',e=>{if(e.isTrusted&&e.target&&e.target.type==='password')send()},true);document.addEventListener('submit',e=>{if(e.isTrusted&&navigator.userActivation.isActive)send()},true);document.addEventListener('keydown',e=>{if(e.isTrusted&&e.key==='Enter'&&e.target&&e.target.tagName==='INPUT')send()},true)})()";

pub fn offers() -> bool {
    store::setting("offer_pass").and_then(|v| v.as_bool()).unwrap_or(true)
}

const CDP: i32 = 1_950_000_000;

pub fn arm(browser: &Browser) {
    let mut seed = [0u8; 16];
    if !offers() || unsafe { BCryptGenRandom(std::ptr::null_mut(), seed.as_mut_ptr(), 16, BCRYPT_USE_SYSTEM_PREFERRED_RNG) } != 0 {
        return;
    }
    let bid = browser.identifier();
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        if !s.watch.iter().any(|w| w.0 == bid) {
            s.watch.push((bid, format!("nisli-watch-{}:", hex(&seed))));
        }
    });
    cdp(browser, 0, "Page.getFrameTree", json!({}));
}

fn cdp(browser: &Browser, step: i32, method: &str, params: Value) {
    let Some(host) = browser.host() else {
        return;
    };
    let bid = browser.identifier();
    let hooked = STATE.with(|s| s.borrow().hooks.iter().any(|h| h.0 == bid));
    if let Some(hook) = (!hooked).then(|| host.add_dev_tools_message_observer(Some(&mut crate::engine::vault_watch()))).flatten() {
        STATE.with(|s| s.borrow_mut().hooks.push((bid, hook)));
    }
    host.send_dev_tools_message(Some(json!({ "id": CDP + step, "method": method, "params": params }).to_string().as_bytes()));
}

pub fn answered(browser: &Browser, id: i32, ok: bool, result: &[u8]) {
    if !ok || !(CDP..CDP + 6).contains(&id) {
        return;
    }
    let (bid, step) = (browser.identifier(), id - CDP);
    let found: Value = serde_json::from_slice(result).unwrap_or(Value::Null);
    match step {
        0 | 3 => {
            if let Some(frame) = found.get("frameTree").and_then(|t| t.get("frame")?.get("id")) {
                cdp(browser, step + 1, "Page.createIsolatedWorld", json!({ "frameId": frame, "worldName": "nisli" }));
            }
        }
        1 | 4 => {
            let code = if step == 4 { Some(GRAB.to_string()) } else { STATE.with(|s| s.borrow().watch.iter().find(|w| w.0 == bid).map(|w| WATCH.replace("@@", &w.1))) };
            if let (Some(ctx), Some(code)) = (found.get("executionContextId"), code) {
                cdp(browser, step + 1, "Runtime.evaluate", json!({ "expression": code, "contextId": ctx, "returnByValue": true }));
            }
        }
        5 => {
            let _scope = shell::scope_of(bid);
            let found = found.get("result").and_then(|r| r.get("value")).cloned().unwrap_or(Value::Null);
            let pass = found.get("p").and_then(Value::as_str).unwrap_or("").to_string();
            let user = found.get("u").and_then(Value::as_str).unwrap_or("").to_string();
            if pass.is_empty() {
                overlay::toast("Type the password into the page first, then save it");
            } else {
                begin(Job::Save { host: key_of(found.get("h").and_then(Value::as_str).unwrap_or("")), user, pass });
            }
        }
        _ => {}
    }
}

pub fn gone(bid: i32) {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.watch.retain(|w| w.0 != bid);
        s.hooks.retain(|h| h.0 != bid);
    });
}

pub fn noticed(text: &str, bid: i32) -> bool {
    let mark = STATE.with(|s| s.borrow().watch.iter().find(|w| w.0 == bid).map(|w| w.1.clone())).unwrap_or_default();
    let Some(body) = (!mark.is_empty()).then(|| text.strip_prefix(mark.as_str())).flatten() else {
        return false;
    };
    let found: Value = serde_json::from_str(body).unwrap_or(Value::Null);
    let pass = found.get("p").and_then(Value::as_str).unwrap_or("").to_string();
    let user = found.get("u").and_then(Value::as_str).unwrap_or("").to_string();
    let host = key_of(found.get("h").and_then(Value::as_str).unwrap_or(""));
    if pass.is_empty() || host.is_empty() || !offers() || hosts().contains(&host) {
        return true;
    }
    let fresh = STATE.with(|s| {
        let mut s = s.borrow_mut();
        let same = s.offer.as_ref().is_some_and(|o| o.0 == host && o.2 == pass);
        s.offer = Some((host.to_string(), user, pass));
        !same
    });
    if fresh {
        overlay::offer(&format!("Save the password for {}?", overlay::short_host(&host)), "Save", crate::cmd::Cmd::SaveOffer);
    }
    true
}

pub fn take_offer() {
    if let Some((host, user, pass)) = STATE.with(|s| s.borrow_mut().offer.take()) {
        begin(Job::Save { host, user, pass });
    }
}

pub fn reset() {
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.job = None;
        s.pin.clear();
        s.first = None;
        s.old = None;
        s.note.clear();
    });
}

pub fn fill() {
    let host = here();
    if host.is_empty() {
        return overlay::toast("Open the sign-in page first");
    }
    if !hosts().contains(&host) {
        return overlay::toast(&format!("No password saved for {host}"));
    }
    begin(Job::Fill(host));
}

const GRAB: &str = "(()=>{const all=[...document.querySelectorAll('input[type=password]')];const p=all.find(e=>e.value&&e.offsetParent!==null)||all.find(e=>e.value);let u='';if(p){const f=p.form||document;const c=[...f.querySelectorAll('input')].filter(e=>['text','email','tel',''].includes((e.getAttribute('type')||'').toLowerCase())&&e.value);const b=c.filter(e=>e.compareDocumentPosition(p)&4);u=(b[b.length-1]||c[0]||{}).value||''}return{u,p:p?p.value:'',h:location.href}})()";

const PUT: &str = "(()=>{const d=@@;const set=(e,v)=>{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);e.dispatchEvent(new Event('input',{bubbles:true}));e.dispatchEvent(new Event('change',{bubbles:true}))};const all=[...document.querySelectorAll('input[type=password]')];const p=all.find(e=>e.offsetParent!==null)||all[0];const f=(p&&p.form)||document;const c=[...f.querySelectorAll('input')].filter(e=>['text','email','tel',''].includes((e.getAttribute('type')||'').toLowerCase())&&e.offsetParent!==null);const u=p?c.filter(e=>e.compareDocumentPosition(p)&4).pop():c[0];if(u&&d.u)set(u,d.u);if(p)set(p,d.p)})()";

pub fn save() {
    let Some(browser) = shell::active_target().filter(|t| t.1.starts_with("http")).and_then(|t| shell::browser_of(t.0)) else {
        return overlay::toast("Open the sign-in page first");
    };
    cdp(&browser, 3, "Page.getFrameTree", json!({}));
}

pub fn view() -> View {
    let vault = read();
    let fresh = vault.is_none();
    let locked = vault.as_ref().map(wait).unwrap_or(0);
    STATE.with(|s| {
        let s = s.borrow();
        let (title, line) = if fresh || s.old.is_some() {
            let again = s.old.is_some();
            if s.first.is_some() {
                (if again { "Repeat the new PIN" } else { "Repeat the PIN" }.to_string(), "Type it once more to be sure".to_string())
            } else if again {
                ("Choose a new PIN".to_string(), "4 to 6 digits, then Enter.".to_string())
            } else {
                ("Choose a PIN".to_string(), "4 to 6 digits, then Enter.".to_string())
            }
        } else {
            let line = match &s.job {
                Some(Job::Fill(host)) => format!("Enter your PIN to fill {host}"),
                Some(Job::Save { host, .. }) => format!("Enter your PIN to save {host}"),
                Some(Job::Import(list)) => format!("Enter your PIN to import {} {}", list.len(), if list.len() == 1 { "password" } else { "passwords" }),
                Some(Job::Export(_)) => "Enter your PIN to export every password".to_string(),
                Some(Job::Rekey) => "Enter your current PIN first".to_string(),
                Some(Job::Setup) | None => "Enter your PIN".to_string(),
            };
            (if matches!(s.job, Some(Job::Rekey)) { "Change PIN" } else { "Unlock vault" }.to_string(), line)
        };
        let note = if locked > 0 { format!("Locked. Try again in {locked} s") } else { s.note.clone() };
        View { title, line, filled: s.pin.len(), dots: s.pin.len().clamp(4, 6), note }
    })
}

fn wrong() {
    let Some(mut vault) = read() else {
        return;
    };
    let tries = vault.get("tries").and_then(Value::as_u64).unwrap_or(0) + 1;
    let note = if tries >= 5 {
        let locks = vault.get("locks").and_then(Value::as_u64).unwrap_or(0);
        vault.insert("locked_until".to_string(), json!(now() + 60 * (1u64 << locks.min(10))));
        vault.insert("locks".to_string(), json!(locks + 1));
        vault.insert("tries".to_string(), json!(0));
        String::new()
    } else {
        vault.insert("tries".to_string(), json!(tries));
        format!("Wrong PIN. {} {} left", 5 - tries, if 5 - tries == 1 { "try" } else { "tries" })
    };
    write(&vault);
    STATE.with(|s| {
        let mut s = s.borrow_mut();
        s.pin.clear();
        s.note = note;
    });
}

fn finish(mut vault: Map<String, Value>, pin: &str, kept: Option<String>) {
    vault.insert("tries".to_string(), json!(0));
    vault.insert("locks".to_string(), json!(0));
    vault.insert("locked_until".to_string(), json!(0));
    let job = STATE.with(|s| s.borrow_mut().job.take());
    if matches!(job, Some(Job::Rekey)) {
        write(&vault);
        STATE.with(|s| {
            let mut s = s.borrow_mut();
            s.job = Some(Job::Rekey);
            s.old = Some(pin.to_string());
            s.pin.clear();
            s.first = None;
            s.note.clear();
        });
        return;
    }
    let said = match job {
        Some(Job::Fill(host)) => {
            let secret = vault
                .get("sites")
                .and_then(|s| s.get(&host))
                .and_then(Value::as_str)
                .and_then(unhex)
                .and_then(|sealed| crypt(&sealed, Some(pin), false))
                .and_then(|plain| serde_json::from_slice::<Value>(&plain).ok());
            write(&vault);
            match secret {
                Some(_) if here() != host => "The page changed, nothing was filled".to_string(),
                Some(secret) => {
                    shell::script(&PUT.replace("@@", &secret.to_string()));
                    "Filled from the vault".to_string()
                }
                None => "That password could not be read".to_string(),
            }
        }
        Some(Job::Save { host, user, pass }) => {
            let sealed = crypt(json!({ "u": user, "p": pass }).to_string().as_bytes(), Some(pin), true);
            match sealed {
                Some(sealed) => {
                    if !vault.get("sites").is_some_and(Value::is_object) {
                        vault.insert("sites".to_string(), json!({}));
                    }
                    if let Some(sites) = vault.get_mut("sites").and_then(Value::as_object_mut) {
                        sites.insert(host.clone(), json!(hex(&sealed)));
                    }
                    if write(&vault) { format!("Saved {host} in the vault") } else { "The vault could not be written".to_string() }
                }
                None => "The vault could not be written".to_string(),
            }
        }
        Some(Job::Import(list)) => {
            if !vault.get("sites").is_some_and(Value::is_object) {
                vault.insert("sites".to_string(), json!({}));
            }
            let mut added = 0;
            let mut skipped = 0;
            if let Some(sites) = vault.get_mut("sites").and_then(Value::as_object_mut) {
                for (host, user, pass) in list {
                    if sites.contains_key(&host) {
                        skipped += 1;
                        continue;
                    }
                    if let Some(sealed) = crypt(json!({ "u": user, "p": pass }).to_string().as_bytes(), Some(pin), true) {
                        sites.insert(host, json!(hex(&sealed)));
                        added += 1;
                    }
                }
            }
            if !write(&vault) {
                "The vault could not be written".to_string()
            } else if skipped > 0 {
                format!("{added} imported, {skipped} already in the vault")
            } else {
                format!("{added} {} imported into the vault", if added == 1 { "password" } else { "passwords" })
            }
        }
        Some(Job::Export(path)) => {
            let mut out = String::from("name,url,username,password\n");
            let mut total = 0;
            if let Some(sites) = vault.get("sites").and_then(Value::as_object) {
                for (host, sealed) in sites {
                    let secret = sealed.as_str().and_then(unhex).and_then(|sealed| crypt(&sealed, Some(pin), false)).and_then(|plain| serde_json::from_slice::<Value>(&plain).ok());
                    if let Some(secret) = secret {
                        let field = |key: &str| crate::data::quote(secret.get(key).and_then(Value::as_str).unwrap_or(""));
                        out.push_str(&format!("{},{},{},{}\n", crate::data::quote(host), crate::data::quote(&if host.contains("://") { format!("{host}/") } else { format!("https://{host}/") }), field("u"), field("p")));
                        total += 1;
                    }
                }
            }
            write(&vault);
            match std::fs::write(&path, out) {
                Ok(()) => format!("{total} {} exported. That file is not locked, delete it when you are done.", if total == 1 { "password" } else { "passwords" }),
                Err(_) => "That file could not be written".to_string(),
            }
        }
        Some(Job::Setup) => {
            if write(&vault) { "PIN set".to_string() } else { "The vault could not be written".to_string() }
        }
        Some(Job::Rekey) | None => String::new(),
    };
    overlay::close();
    overlay::toast(&if let Some(name) = kept { format!("{said}. The old vault could not be read and was kept as {name}") } else { said });
}

fn rekey(vault: &Map<String, Value>, old: &str, new: &str) -> bool {
    let mut next = vault.clone();
    let mut sites = Map::new();
    if let Some(list) = vault.get("sites").and_then(Value::as_object) {
        for (host, sealed) in list {
            let moved = sealed.as_str().and_then(unhex).and_then(|sealed| crypt(&sealed, Some(old), false)).and_then(|plain| crypt(&plain, Some(new), true));
            match moved {
                Some(moved) => {
                    sites.insert(host.clone(), json!(hex(&moved)));
                }
                None => return false,
            }
        }
    }
    let Some(check) = crypt(b"nisli", Some(new), true) else {
        return false;
    };
    next.insert("check".to_string(), json!(hex(&check)));
    next.insert("sites".to_string(), Value::Object(sites));
    write(&next)
}

fn submit(enter: bool) {
    let pin = STATE.with(|s| s.borrow().pin.clone());
    let old = STATE.with(|s| s.borrow().old.clone());
    match read().filter(|_| old.is_none()) {
        Some(vault) => {
            if wait(&vault) > 0 || !(pin.len() == 6 || (enter && pin.len() >= 4)) {
                return;
            }
            if unlocks(&vault, &pin) {
                finish(vault, &pin, None);
            } else {
                wrong();
            }
        }
        None => {
            if !(pin.len() == 6 || (enter && pin.len() >= 4)) {
                return;
            }
            let first = STATE.with(|s| s.borrow().first.clone());
            match first {
                None => STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.first = Some(pin.clone());
                    s.pin.clear();
                    s.note.clear();
                }),
                Some(first) if first == pin && old.is_some() => {
                    let done = read().is_some_and(|vault| rekey(&vault, old.as_deref().unwrap_or(""), &pin));
                    reset();
                    overlay::close();
                    overlay::toast(if done { "PIN changed" } else { "The PIN could not be changed" });
                }
                Some(first) if first == pin => {
                    let bad = exists();
                    let keep = format!("vault.bin.bad-{}", now());
                    if bad && std::fs::rename(file(), file().with_file_name(&keep)).is_err() {
                        return STATE.with(|s| s.borrow_mut().note = "The vault could not be created".to_string());
                    }
                    let mut vault = Map::new();
                    match crypt(b"nisli", Some(&pin), true) {
                        Some(check) => {
                            vault.insert("check".to_string(), json!(hex(&check)));
                            vault.insert("sites".to_string(), json!({}));
                            finish(vault, &pin, bad.then_some(keep));
                        }
                        None => STATE.with(|s| s.borrow_mut().note = "The vault could not be created".to_string()),
                    }
                }
                Some(_) => STATE.with(|s| {
                    let mut s = s.borrow_mut();
                    s.first = None;
                    s.pin.clear();
                    s.note = "Those did not match. Start again.".to_string();
                }),
            }
        }
    }
}

pub fn key(code: i32) -> bool {
    let digit = match code {
        0x30..=0x39 => Some((code - 0x30) as u8),
        0x60..=0x69 => Some((code - 0x60) as u8),
        _ => None,
    };
    match (digit, code) {
        (Some(d), _) => {
            let added = STATE.with(|s| {
                let mut s = s.borrow_mut();
                if s.pin.len() < 6 {
                    s.pin.push((b'0' + d) as char);
                    s.note.clear();
                    true
                } else {
                    false
                }
            });
            if added {
                submit(false);
            }
        }
        (_, 0x08) => STATE.with(|s| {
            s.borrow_mut().pin.pop();
        }),
        (_, 0x0D) => submit(true),
        (_, 0x1B) => return false,
        _ => {}
    }
    true
}
