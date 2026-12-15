use crate::{bar, engine, paint, shell, store};
use cef::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

pub const SENT: u32 = WM_APP + 21;
pub const GRAB: usize = 41;

static FILES: &[(&str, &[u8])] = &[
    ("index.html", include_bytes!("../assets/devtools/index.html")),
    ("base.css", include_bytes!("../assets/devtools/base.css")),
    ("panels.css", include_bytes!("../assets/devtools/panels.css")),
    ("page.css", include_bytes!("../assets/devtools/page.css")),
    ("icons.js", include_bytes!("../assets/devtools/icons.js")),
    ("cdp.js", include_bytes!("../assets/devtools/cdp.js")),
    ("core.js", include_bytes!("../assets/devtools/core.js")),
    ("elements.js", include_bytes!("../assets/devtools/elements.js")),
    ("console.js", include_bytes!("../assets/devtools/console.js")),
    ("sources.js", include_bytes!("../assets/devtools/sources.js")),
    ("storage.js", include_bytes!("../assets/devtools/storage.js")),
    ("network.js", include_bytes!("../assets/devtools/network.js")),
    ("forge.js", include_bytes!("../assets/devtools/forge.js")),
    ("hunt.js", include_bytes!("../assets/devtools/hunt.js")),
    ("extra.js", include_bytes!("../assets/devtools/extra.js")),
    ("fonts/RecursiveSansLnrSt-Regular.ttf", include_bytes!("../assets/fonts/RecursiveSansLnrSt-Regular.ttf")),
    ("fonts/RecursiveSansLnrSt-SemiBold.ttf", include_bytes!("../assets/fonts/RecursiveSansLnrSt-SemiBold.ttf")),
    ("fonts/RecursiveMonoLnrSt-Regular.ttf", include_bytes!("../assets/fonts/RecursiveMonoLnrSt-Regular.ttf")),
];

#[derive(Clone, Copy, PartialEq)]
enum Dock {
    Right,
    Bottom,
    Float,
}

impl Dock {
    fn name(self) -> &'static str {
        match self {
            Dock::Right => "right",
            Dock::Bottom => "bottom",
            Dock::Float => "float",
        }
    }
    fn parse(s: &str) -> Dock {
        match s {
            "bottom" => Dock::Bottom,
            "float" => Dock::Float,
            _ => Dock::Right,
        }
    }
}

struct Dev {
    hwnd: HWND,
    browser: Option<Browser>,
    target: i32,
    url: String,
    watch: Option<Registration>,
    page: Option<BrowserHost>,
    ready: bool,
    dock: Dock,
    size: i32,
    rect: Rect,
    cleanup: Vec<String>,
    picking: bool,
    pending: Vec<String>,
    float: HWND,
}

thread_local! {
    static DEVS: RefCell<Vec<Dev>> = const { RefCell::new(Vec::new()) };
    static GRABBING: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
}

static OUTBOX: Mutex<Vec<(isize, String)>> = Mutex::new(Vec::new());
static WRITTEN: AtomicBool = AtomicBool::new(false);
static FLOAT_CLASS: std::sync::Once = std::sync::Once::new();

fn page_url() -> String {
    let dir = std::path::Path::new(store::root()).join("devtools");
    if !WRITTEN.swap(true, Ordering::Relaxed) {
        for (name, bytes) in FILES {
            let path = dir.join(name);
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            let same = std::fs::read(&path).map(|old| old == *bytes).unwrap_or(false);
            if !same {
                let _ = std::fs::write(&path, bytes);
            }
        }
    }
    let path = dir.join("index.html").to_string_lossy().replace('\\', "/");
    let encoded: String = path.chars().map(|c| if c == ' ' { "%20".to_string() } else if c == '#' { "%23".to_string() } else { c.to_string() }).collect();
    format!("file:///{encoded}")
}

fn with<R>(hwnd: HWND, f: impl FnOnce(&mut Dev) -> R) -> Option<R> {
    DEVS.with(|d| d.borrow_mut().iter_mut().find(|d| d.hwnd == hwnd).map(f))
}

fn by_bid<R>(bid: i32, f: impl FnOnce(&mut Dev) -> R) -> Option<R> {
    DEVS.with(|d| d.borrow_mut().iter_mut().find(|d| d.browser.as_ref().is_some_and(|b| b.identifier() == bid)).map(f))
}

pub fn is_open() -> bool {
    with(shell::window(), |_| ()).is_some()
}

pub fn attached(bid: i32) -> bool {
    DEVS.with(|d| d.borrow().iter().any(|d| d.target == bid))
}

fn child(browser: &Browser) -> HWND {
    browser.host().map(|h| h.window_handle().0.cast()).unwrap_or(std::ptr::null_mut())
}

pub fn toggle() {
    if is_open() { close(shell::window()) } else { open(None) }
}

pub fn open(view: Option<&str>) {
    let hwnd = shell::window();
    if hwnd.is_null() {
        return;
    }
    if is_open() {
        if let Some(v) = view {
            send_host(hwnd, json!({ "type": "view", "view": v }));
        }
        focus(hwnd);
        return;
    }
    let dock = Dock::parse(store::setting("dev_dock").and_then(|v| v.as_str().map(String::from)).as_deref().unwrap_or("right"));
    let dock = if dock == Dock::Float { Dock::Right } else { dock };
    let size = store::setting("dev_size").and_then(|v| v.as_i64()).unwrap_or(560) as i32;
    let size_bottom = store::setting("dev_size_bottom").and_then(|v| v.as_i64()).unwrap_or(340) as i32;
    DEVS.with(|d| {
        d.borrow_mut().push(Dev {
            hwnd,
            browser: None,
            target: -1,
            url: String::new(),
            watch: None,
            page: None,
            ready: false,
            dock,
            size: if dock == Dock::Bottom { size_bottom } else { size },
            rect: Rect::default(),
            cleanup: Vec::new(),
            picking: false,
            pending: Vec::new(),
            float: std::ptr::null_mut(),
        })
    });
    let browser = shell::spawn_dev(&page_url(), engine::dev_client());
    with(hwnd, |d| d.browser = browser);
    if let Some(v) = view {
        send_host(hwnd, json!({ "type": "view", "view": v }));
    }
    shell::reflow();
    sync(hwnd);
}

pub fn close(hwnd: HWND) {
    let Some(dev) = DEVS.with(|d| {
        let mut list = d.borrow_mut();
        let i = list.iter().position(|d| d.hwnd == hwnd)?;
        Some(list.remove(i))
    }) else {
        return;
    };
    detach_target(dev.page, &dev.cleanup);
    if let Some(host) = dev.browser.as_ref().and_then(|b| b.host()) {
        host.close_browser(1);
    }
    if !dev.float.is_null() {
        unsafe { DestroyWindow(dev.float) };
    }
    shell::reflow();
    shell::focus_page();
}

pub fn window_gone(hwnd: HWND) {
    close(hwnd);
}

pub fn gone(bid: i32) {
    let hwnd = by_bid(bid, |d| d.hwnd);
    if let Some(hwnd) = hwnd {
        if let Some(dev) = DEVS.with(|d| {
            let mut list = d.borrow_mut();
            let i = list.iter().position(|d| d.hwnd == hwnd)?;
            Some(list.remove(i))
        }) {
            detach_target(dev.page, &dev.cleanup);
            if !dev.float.is_null() {
                unsafe { DestroyWindow(dev.float) };
            }
            let _scope = shell::enter(hwnd);
            shell::reflow();
        }
    }
}

fn detach_target(page: Option<BrowserHost>, cleanup: &[String]) {
    if let Some(host) = page {
        let mut id = 1_900_000_000u32;
        for msg in cleanup {
            if let Ok(mut v) = serde_json::from_str::<Value>(msg) {
                id += 1;
                v["id"] = json!(id);
                host.send_dev_tools_message(Some(v.to_string().as_bytes()));
            }
        }
        for group in ["console", "nisli-el", "nisli-ev"] {
            id += 1;
            host.send_dev_tools_message(Some(json!({ "id": id, "method": "Runtime.releaseObjectGroup", "params": { "objectGroup": group } }).to_string().as_bytes()));
        }
        for method in ["Overlay.setInspectMode", "Overlay.hideHighlight", "Fetch.disable", "Debugger.disable", "Overlay.disable", "CSS.disable", "DOM.disable", "Log.disable", "Runtime.disable", "Page.disable", "IndexedDB.disable", "Network.disable"] {
            id += 1;
            let params = if method == "Overlay.setInspectMode" { json!({ "mode": "none" }) } else { json!({}) };
            host.send_dev_tools_message(Some(json!({ "id": id, "method": method, "params": params }).to_string().as_bytes()));
        }
        shell::rechoke(&host);
    }
}

pub fn carve(hwnd: HWND, rc: Rect, k: f32) -> Rect {
    DEVS.with(|d| {
        let mut list = d.borrow_mut();
        let Some(dev) = list.iter_mut().find(|d| d.hwnd == hwnd) else {
            return rc.clone();
        };
        if dev.dock == Dock::Float || dev.browser.is_none() {
            dev.rect = Rect::default();
            return rc.clone();
        }
        match dev.dock {
            Dock::Bottom => {
                let h = ((dev.size as f32 * k) as i32).clamp((160.0 * k) as i32, (rc.height - (120.0 * k) as i32).max((160.0 * k) as i32));
                dev.rect = Rect { x: rc.x, y: rc.y + rc.height - h, width: rc.width, height: h };
                Rect { x: rc.x, y: rc.y, width: rc.width, height: (rc.height - h).max(1) }
            }
            _ => {
                let w = ((dev.size as f32 * k) as i32).clamp((300.0 * k) as i32, (rc.width - (260.0 * k) as i32).max((300.0 * k) as i32));
                dev.rect = Rect { x: rc.x + rc.width - w, y: rc.y, width: w, height: rc.height };
                Rect { x: rc.x, y: rc.y, width: (rc.width - w).max(1), height: rc.height }
            }
        }
    })
}

pub fn place(hwnd: HWND) {
    let Some((win, rc, float)) = with(hwnd, |d| (d.browser.as_ref().map(child), d.rect.clone(), d.dock == Dock::Float)) else {
        return;
    };
    let Some(win) = win.filter(|w| !w.is_null()) else {
        return;
    };
    if float {
        return;
    }
    unsafe { SetWindowPos(win, HWND_TOP, rc.x, rc.y, rc.width.max(1), rc.height.max(1), SWP_SHOWWINDOW | SWP_NOACTIVATE) };
}

pub fn sync(hwnd: HWND) {
    let Some((target, url)) = with(hwnd, |d| (d.target, d.url.clone())) else {
        return;
    };
    let now = shell::active_target();
    let bid = now.as_ref().map(|t| t.0).unwrap_or(-1);
    if bid != target {
        let (cleanup, page) = with(hwnd, |d| (std::mem::take(&mut d.cleanup), d.page.take())).unwrap_or_default();
        detach_target(page, &cleanup);
        let page = if bid >= 0 { shell::browser_of(bid).and_then(|b| b.host()) } else { None };
        let watch = page.as_ref().and_then(|h| h.add_dev_tools_message_observer(Some(&mut engine::dev_watch())));
        with(hwnd, |d| {
            d.target = bid;
            d.watch = watch;
            d.page = page;
            d.cleanup.clear();
            d.picking = false;
            d.url = now.as_ref().map(|t| t.1.clone()).unwrap_or_default();
        });
        announce(hwnd);
    } else if let Some(t) = now.filter(|t| t.1 != url) {
        with(hwnd, |d| d.url = t.1.clone());
        send_host(hwnd, json!({ "type": "url", "url": t.1, "title": t.2 }));
    }
}

fn announce(hwnd: HWND) {
    let now = shell::active_target();
    let dock = with(hwnd, |d| d.dock.name()).unwrap_or("right");
    let msg = match now {
        Some((bid, url, title, live, proxy)) => json!({ "type": "target", "id": bid, "url": url, "title": title, "live": live && bid >= 0, "dock": dock, "proxy": proxy.unwrap_or_default() }),
        None => json!({ "type": "target", "id": -1, "url": "", "title": "", "live": false, "dock": dock }),
    };
    send_host(hwnd, msg);
}

fn theme_msg() -> Value {
    let w = paint::warm();
    let hex = format!("#{:02x}{:02x}{:02x}", (w[0] * 255.0) as u8, (w[1] * 255.0) as u8, (w[2] * 255.0) as u8);
    json!({ "type": "theme", "hue": paint::hue(), "accent": hex })
}

pub fn retheme() {
    let all: Vec<HWND> = DEVS.with(|d| d.borrow().iter().map(|d| d.hwnd).collect());
    for hwnd in all {
        send_host(hwnd, theme_msg());
    }
}

fn js(hwnd: HWND, code: &str) {
    let frame = with(hwnd, |d| d.browser.as_ref().and_then(|b| b.main_frame())).flatten();
    if let Some(frame) = frame {
        frame.execute_java_script(Some(&CefString::from(code)), None, 0);
    }
}

fn send_host(hwnd: HWND, msg: Value) {
    let code = format!("__nisli.host({msg})");
    let ready = with(hwnd, |d| {
        if !d.ready {
            d.pending.push(code.clone());
        }
        d.ready
    });
    if ready == Some(true) {
        js(hwnd, &code);
    }
}

pub fn message(bid: i32, text: &str) -> bool {
    let Some(hwnd) = by_bid(bid, |d| d.hwnd) else {
        return false;
    };
    if let Some(raw) = text.strip_prefix("nisli-cdp:") {
        let (to, raw) = raw.split_once(':').unwrap_or_default();
        let target = with(hwnd, |d| d.target).filter(|t| to.parse::<i32>().ok() == Some(*t)).unwrap_or(-1);
        if let Some(host) = shell::browser_of(target).and_then(|b| b.host()) {
            host.send_dev_tools_message(Some(raw.as_bytes()));
        }
        return true;
    }
    let Some(raw) = text.strip_prefix("nisli-dev:") else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(raw) else {
        return true;
    };
    let s = |k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
    let _scope = shell::enter(hwnd);
    match s("op").as_str() {
        "ready" => {
            let pending = with(hwnd, |d| {
                d.ready = true;
                std::mem::take(&mut d.pending)
            })
            .unwrap_or_default();
            js(hwnd, &format!("__nisli.host({})", theme_msg()));
            for code in pending {
                js(hwnd, &code);
            }
            announce(hwnd);
        }
        "close" => close(hwnd),
        "dock" => set_dock(hwnd, Dock::parse(&s("to"))),
        "grab" => {
            GRABBING.with(|g| g.set(hwnd));
            unsafe { SetTimer(hwnd, GRAB, 8, None) };
        }
        "cleanup" => {
            let list = v.get("msgs").and_then(|m| m.as_array()).map(|a| a.iter().map(|x| x.to_string()).collect()).unwrap_or_default();
            with(hwnd, |d| d.cleanup = list);
        }
        "copy" => bar::copy(hwnd, &s("text")),
        "open" => {
            let url = s("url");
            if url.starts_with("http://") || url.starts_with("https://") {
                shell::open(&url);
            }
        }
        "picking" => {
            let on = v.get("on").and_then(|x| x.as_bool()).unwrap_or(false);
            let target = with(hwnd, |d| {
                d.picking = on;
                d.target
            });
            if on {
                if let Some(host) = target.and_then(shell::browser_of).and_then(|b| b.host()) {
                    host.set_focus(1);
                }
            }
        }
        "focus" => focus(hwnd),
        "rechoke" => {
            if let Some(host) = with(hwnd, |d| d.target).and_then(shell::browser_of).and_then(|b| b.host()) {
                shell::rechoke(&host);
            }
        }
        "send" => send_request(hwnd, &v),
        "proxy" => {
            let server = s("server");
            let ok = shell::proxy_tab(&server);
            send_host(hwnd, json!({ "type": "proxy", "server": if ok.is_ok() { server.clone() } else { String::new() }, "error": ok.err() }));
        }
        "save" => {
            let name = s("name").replace(['/', '\\', ':', '*', '?', '"', '<', '>', '|'], "-");
            let path = crate::downloads::free_path(if name.is_empty() { "findings.md" } else { &name });
            let text = match std::fs::write(&path, s("text")) {
                Ok(()) => format!("Saved to {path}"),
                Err(e) => format!("Could not save: {e}"),
            };
            send_host(hwnd, json!({ "type": "toast", "text": text }));
        }
        _ => {}
    }
    true
}

fn focus(hwnd: HWND) {
    if let Some(host) = with(hwnd, |d| d.browser.as_ref().and_then(|b| b.host())).flatten() {
        host.set_focus(1);
    }
}

pub fn relay(target: i32, raw: &[u8]) {
    let text = String::from_utf8_lossy(raw);
    let head = text.get(..24).unwrap_or(&text);
    if let Some(rest) = head.strip_prefix("{\"id\":") {
        let digits: String = rest.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.parse::<u64>().map(|n| n < 1_000_000 || n >= 1_900_000_000).unwrap_or(true) {
            return;
        }
    }
    let hwnds: Vec<HWND> = DEVS.with(|d| d.borrow().iter().filter(|d| d.target == target && d.ready).map(|d| d.hwnd).collect());
    for hwnd in hwnds {
        js(hwnd, &format!("__nisli.recv({text})"));
    }
}

pub fn key(bid: i32, code: i32, ctrl: bool, shift: bool, alt: bool) -> bool {
    let Some(hwnd) = by_bid(bid, |d| d.hwnd) else {
        return false;
    };
    let _scope = shell::enter(hwnd);
    if code == 0x7B && !ctrl && !alt {
        close(hwnd);
        return true;
    }
    if ctrl && shift && !alt {
        match code {
            0x43 => {
                send_host(hwnd, json!({ "type": "pick" }));
                return true;
            }
            0x49 => {
                close(hwnd);
                return true;
            }
            0x4A => {
                send_host(hwnd, json!({ "type": "view", "view": "console" }));
                return true;
            }
            _ => {}
        }
    }
    if !ctrl && !alt {
        return false;
    }
    let page_keys = [0x41, 0x43, 0x46, 0x4C, 0x50, 0x56, 0x58, 0x59, 0x5A, 0x0D, 0x25, 0x26, 0x27, 0x28, 0x08, 0x2E];
    if ctrl && !alt && (page_keys.contains(&code) || (0x31..=0x39).contains(&code)) {
        return false;
    }
    crate::cmd::hotkey(code, ctrl, shift, alt)
}

pub fn page_key(bid: i32, code: i32) -> bool {
    if code != 0x1B {
        return false;
    }
    let hwnd = DEVS.with(|d| d.borrow().iter().find(|d| d.target == bid && d.picking).map(|d| d.hwnd));
    let Some(hwnd) = hwnd else {
        return false;
    };
    with(hwnd, |d| d.picking = false);
    send_host(hwnd, json!({ "type": "unpick" }));
    true
}

pub fn pick() {
    open(None);
    send_host(shell::window(), json!({ "type": "pick" }));
}

pub fn inspect_at(x: i32, y: i32) {
    open(Some("elements"));
    send_host(shell::window(), json!({ "type": "inspect", "x": x, "y": y }));
}

fn set_dock(hwnd: HWND, dock: Dock) {
    let Some((old, win, float)) = with(hwnd, |d| (d.dock, d.browser.as_ref().map(child), d.float)) else {
        return;
    };
    if old == dock {
        return;
    }
    let win = win.unwrap_or(std::ptr::null_mut());
    let size = match dock {
        Dock::Bottom => store::setting("dev_size_bottom").and_then(|v| v.as_i64()).unwrap_or(340) as i32,
        _ => store::setting("dev_size").and_then(|v| v.as_i64()).unwrap_or(560) as i32,
    };
    if dock == Dock::Float {
        let f = float_window(hwnd);
        if !f.is_null() && !win.is_null() {
            unsafe {
                SetParent(win, f);
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                GetClientRect(f, &mut rc);
                SetWindowPos(win, HWND_TOP, 0, 0, rc.right, rc.bottom, SWP_SHOWWINDOW);
                ShowWindow(f, SW_SHOW);
            }
        }
        with(hwnd, |d| {
            d.dock = dock;
            d.float = f;
        });
    } else {
        if old == Dock::Float && !win.is_null() {
            unsafe { SetParent(win, hwnd) };
        }
        with(hwnd, |d| {
            d.dock = dock;
            d.size = size;
            d.float = std::ptr::null_mut();
        });
        if !float.is_null() {
            unsafe { DestroyWindow(float) };
        }
    }
    store::set_setting("dev_dock", json!(dock.name()));
    shell::reflow();
    send_host(hwnd, json!({ "type": "dock", "dock": dock.name() }));
}

fn float_window(owner: HWND) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        FLOAT_CLASS.call_once(|| {
            let class = WNDCLASSW {
                lpfnWndProc: Some(float_proc),
                hInstance: instance,
                lpszClassName: w!("NisliDevFloat"),
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hIcon: LoadIconW(instance, 1 as _),
                ..std::mem::zeroed()
            };
            RegisterClassW(&class);
        });
        let k = shell::dpi(owner);
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        GetWindowRect(owner, &mut rc);
        let (w, h) = ((960.0 * k) as i32, (660.0 * k) as i32);
        CreateWindowExW(
            0,
            w!("NisliDevFloat"),
            w!("Nisli DevTools"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            rc.left + (60.0 * k) as i32,
            rc.top + (80.0 * k) as i32,
            w,
            h,
            owner,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    }
}

unsafe extern "system" fn float_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            let first = unsafe { GetWindow(hwnd, GW_CHILD) };
            if !first.is_null() {
                let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                unsafe {
                    GetClientRect(hwnd, &mut rc);
                    SetWindowPos(first, HWND_TOP, 0, 0, rc.right, rc.bottom, SWP_NOACTIVATE);
                }
            }
            0
        }
        WM_CLOSE => {
            let owner = unsafe { GetWindow(hwnd, GW_OWNER) };
            let _scope = shell::enter(owner);
            set_dock(owner, Dock::Right);
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

pub fn grab_tick(hwnd: HWND) {
    let vk = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { 0x02 } else { 0x01 };
    let held = unsafe { GetAsyncKeyState(vk) } as u16 & 0x8000 != 0;
    let Some((dock, size)) = with(hwnd, |d| (d.dock, d.size)) else {
        unsafe { KillTimer(hwnd, GRAB) };
        return;
    };
    if !held {
        unsafe { KillTimer(hwnd, GRAB) };
        GRABBING.with(|g| g.set(std::ptr::null_mut()));
        store::set_setting(if dock == Dock::Bottom { "dev_size_bottom" } else { "dev_size" }, json!(size));
        return;
    }
    let k = shell::dpi(hwnd);
    let rc = shell::content_rect(hwnd);
    let mut p = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut p);
        ScreenToClient(hwnd, &mut p);
    }
    let next = match dock {
        Dock::Bottom => ((rc.y + rc.height - p.y) as f32 / k) as i32,
        _ => ((rc.x + rc.width - p.x) as f32 / k) as i32,
    };
    if next != size {
        with(hwnd, |d| d.size = next.max(160));
        shell::reflow();
    }
}

fn send_request(hwnd: HWND, v: &Value) {
    let key = v.get("key").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let method = v.get("method").and_then(|x| x.as_str()).unwrap_or("GET").to_uppercase();
    let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let body = v.get("body").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let headers: Vec<(String, String)> = v.get("headers").and_then(|h| h.as_object()).map(|o| o.iter().map(|(k, v)| (k.clone(), v.as_str().unwrap_or("").to_string())).collect()).unwrap_or_default();
    let id = hwnd as isize;
    std::thread::spawn(move || {
        let start = std::time::Instant::now();
        let out = fetch(&method, &url, &headers, &body);
        let ms = start.elapsed().as_secs_f64() * 1000.0;
        let msg = match out {
            Ok((status, heads, text)) => json!({ "type": "sent", "key": key, "status": status, "headers": heads, "body": text, "ms": ms }),
            Err(e) => json!({ "type": "sent", "key": key, "error": e }),
        };
        if let Ok(mut q) = OUTBOX.lock() {
            q.push((id, format!("__nisli.host({msg})")));
        }
        unsafe { PostMessageW(id as HWND, SENT, 0, 0) };
    });
}

fn fetch(method: &str, url: &str, headers: &[(String, String)], body: &str) -> Result<(u16, Vec<(String, String)>, String), String> {
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Only http and https URLs can be sent".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().http_status_as_error(false).max_redirects(0).allow_non_standard_methods(true).timeout_global(Some(std::time::Duration::from_secs(30))).build().into();
    let mut req = ureq::http::Request::builder().method(method).uri(url);
    for (k, v) in headers {
        let low = k.to_lowercase();
        if low.starts_with(':') || ["host", "content-length", "connection", "accept-encoding", "transfer-encoding"].contains(&low.as_str()) {
            continue;
        }
        req = req.header(k.as_str(), v.as_str());
    }
    let req = req.body(body.as_bytes().to_vec()).map_err(|e| e.to_string())?;
    let mut res = agent.run(req).map_err(|e| e.to_string())?;
    let status = res.status().as_u16();
    let heads = res.headers().iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string())).collect();
    let text = res.body_mut().with_config().limit(20_000_000).read_to_string().unwrap_or_else(|e| format!("(could not read the body as text: {e})"));
    Ok((status, heads, text))
}

pub fn drain() {
    let items = OUTBOX.lock().map(|mut q| std::mem::take(&mut *q)).unwrap_or_default();
    for (id, code) in items {
        js(id as HWND, &code);
    }
}
