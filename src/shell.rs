use crate::limit;
use crate::{cmd, engine, overlay, paint, store, strip, tip};
use cef::*;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DwmSetWindowAttribute};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, CreateSolidBrush, MonitorFromRect, ScreenToClient};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS};
use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows_sys::Win32::Foundation::FILETIME;
use windows_sys::Win32::System::Threading::{GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForWindow, GetSystemMetricsForDpi};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, GetKeyState, ReleaseCapture, SetFocus};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

static ICON: &[u8] = include_bytes!("../assets/icon.png");
const FINISH: u32 = WM_APP + 2;
const RELAYOUT: u32 = WM_APP + 3;

struct Tab {
    id: u32,
    browser: Option<Browser>,
    title: String,
    url: String,
    loading: bool,
    back: bool,
    forward: bool,
    icon: u64,
    icon_url: String,
    pinned: bool,
    muted: bool,
    asleep: bool,
    last: Instant,
    asked: Option<Instant>,
    watch: Option<Registration>,
    proxy: Option<String>,
}

impl Tab {
    fn bare(&self) -> bool {
        self.browser.is_none() && !self.asleep
    }

    fn own(&self) -> bool {
        self.url.starts_with("nisli://")
    }

    fn home(&self) -> bool {
        self.bare() && !self.own()
    }

    fn bid(&self) -> i32 {
        self.browser.as_ref().map(|b| b.identifier()).unwrap_or(-1)
    }
}

struct Space {
    name: String,
    icon: String,
    tilt: f32,
    tabs: Vec<Tab>,
    active: usize,
    left: Instant,
}

struct Shell {
    spaces: Vec<Space>,
    space: usize,
    other: Option<u32>,
    ratio: f32,
    glide: Vec<(u32, f32)>,
    glide_at: Instant,
    side: bool,
    hwnd: HWND,
    strip: HWND,
    over: HWND,
    tabs: Vec<Tab>,
    active: usize,
    closing: bool,
    carry: bool,
    sizing: bool,
    showing: Option<bool>,
    mark: Option<usize>,
    private: bool,
    zoom: i32,
}

struct Common {
    strays: Vec<Browser>,
    panels: Vec<Browser>,
    next: u32,
    closed: Vec<String>,
    fetched: bool,
    helper: Option<Browser>,
    steward: Option<Browser>,
    ward: Option<Registration>,
    ready: bool,
    owed: u32,
    stale: bool,
    quitting: bool,
    quiet: bool,
    sealed: bool,
    ctx: Option<RequestContext>,
}

thread_local! {
    static SHELLS: RefCell<Vec<Shell>> = const { RefCell::new(Vec::new()) };
    static COMMON: RefCell<Common> = const {
        RefCell::new(Common {
            strays: Vec::new(),
            panels: Vec::new(),
            next: 1,
            closed: Vec::new(),
            fetched: false,
            helper: None,
            steward: None,
            ward: None,
            ready: false,
            owed: 0,
            stale: false,
            quitting: false,
            quiet: false,
            sealed: false,
            ctx: None,
        })
    };
    static NOW: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static FRONT: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static MAKING: Cell<bool> = const { Cell::new(false) };
    static BEFORE: Cell<HWND> = const { Cell::new(std::ptr::null_mut()) };
    static CLAIMED: Cell<bool> = const { Cell::new(false) };
    static MEMORY: Cell<u32> = const { Cell::new(0) };
    static CPU: Cell<f32> = const { Cell::new(0.0) };
    static PENDING: Cell<(isize, usize)> = const { Cell::new((0, usize::MAX)) };
    static PRELOAD: RefCell<Vec<(isize, u32)>> = const { RefCell::new(Vec::new()) };
    static NORMAL: RefCell<std::collections::HashMap<isize, RECT>> = RefCell::new(std::collections::HashMap::new());
    static SPENT: Cell<Option<(u64, Instant)>> = const { Cell::new(None) };
    static ICONS: Cell<(HICON, HICON)> = const { Cell::new((std::ptr::null_mut(), std::ptr::null_mut())) };
}

static CLASS: std::sync::Once = std::sync::Once::new();

pub struct Scope(HWND);

impl Drop for Scope {
    fn drop(&mut self) {
        NOW.with(|n| n.set(self.0));
    }
}

pub fn enter(hwnd: HWND) -> Scope {
    Scope(NOW.with(|n| n.replace(hwnd)))
}

pub fn window() -> HWND {
    let now = NOW.with(|n| n.get());
    if now.is_null() { FRONT.with(|f| f.get()) } else { now }
}

fn with<R>(f: impl FnOnce(&mut Shell) -> R) -> Option<R> {
    let hwnd = window();
    SHELLS.with(|s| s.borrow_mut().iter_mut().find(|s| s.hwnd == hwnd).map(f))
}

fn common<R>(f: impl FnOnce(&mut Common) -> R) -> R {
    COMMON.with(|c| f(&mut c.borrow_mut()))
}

fn windows() -> Vec<HWND> {
    SHELLS.with(|s| s.borrow().iter().filter(|s| !s.closing).map(|s| s.hwnd).collect())
}

pub fn scope_of(bid: i32) -> Option<Scope> {
    if bid < 0 {
        return None;
    }
    let hwnd = SHELLS.with(|s| s.borrow().iter().find(|s| s.tabs.iter().any(|t| t.bid() == bid)).map(|s| s.hwnd))?;
    Some(enter(hwnd))
}

fn scope_of_tab(id: u32) -> Option<Scope> {
    let hwnd = SHELLS.with(|s| s.borrow().iter().find(|s| s.tabs.iter().chain(s.spaces.iter().flat_map(|sp| sp.tabs.iter())).any(|t| t.id == id)).map(|s| s.hwnd))?;
    Some(enter(hwnd))
}

pub fn refresh_all() {
    for hwnd in windows() {
        let _scope = enter(hwnd);
        strip::refresh();
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(std::iter::once(0)).collect()
}

fn handle(browser: &Browser) -> HWND {
    browser.host().map(|h| h.window_handle().0.cast()).unwrap_or(std::ptr::null_mut())
}

fn scale(hwnd: HWND) -> f32 {
    (unsafe { GetDpiForWindow(hwnd) } as f32 / 96.0).max(0.5)
}

fn client(hwnd: HWND) -> (i32, i32) {
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetClientRect(hwnd, &mut rc) };
    ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1))
}

fn content(hwnd: HWND) -> Rect {
    let (w, h) = client(hwnd);
    let k = scale(hwnd);
    let [left, top, right] = strip::insets(k);
    Rect { x: left, y: top, width: (w - left - right).max(1), height: (h - top - strip::rail(k)).max(1) }
}

pub fn stage() -> [f32; 4] {
    let hwnd = window();
    let rc = crate::devtools::carve(hwnd, content(hwnd), scale(hwnd));
    [rc.x as f32, rc.y as f32, rc.width as f32, rc.height as f32]
}

pub fn find(text: &str, forward: bool, next: bool) {
    if let Some(host) = current().and_then(|b| b.host()) {
        if text.is_empty() {
            host.stop_finding(1);
        } else {
            host.find(Some(&CefString::from(text)), forward as i32, 0, next as i32);
        }
    }
}

pub fn stop_find(clear: bool) {
    if let Some(host) = current().and_then(|b| b.host()) {
        host.stop_finding(clear as i32);
    }
}

fn current() -> Option<Browser> {
    with(|s| s.tabs.get(s.active).and_then(|t| t.browser.clone())).flatten()
}

fn blank(id: u32) -> Tab {
    Tab {
        id,
        browser: None,
        title: String::new(),
        url: String::new(),
        loading: false,
        back: false,
        forward: false,
        icon: 0,
        icon_url: String::new(),
        pinned: false,
        muted: false,
        asleep: false,
        last: Instant::now(),
        asked: None,
        watch: None,
        proxy: None,
    }
}

fn make(spot: Option<[i32; 4]>, private: bool) -> HWND {
    if !private {
        common(|c| c.sealed = false);
    }
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let pick = |size: i32| {
            let made = LoadImageW(instance, 1 as *const u16, IMAGE_ICON, size, size, LR_DEFAULTCOLOR) as HICON;
            if made.is_null() { CreateIconFromResourceEx(ICON.as_ptr(), ICON.len() as u32, 1, 0x00030000, size, size, 0) } else { made }
        };
        let (big, small) = ICONS.with(|i| {
            if i.get().0.is_null() {
                i.set((pick(GetSystemMetrics(SM_CXICON).max(32)), pick(GetSystemMetrics(SM_CXSMICON).max(16))));
            }
            i.get()
        });
        CLASS.call_once(|| {
            let class = WNDCLASSW {
                style: 0,
                lpfnWndProc: Some(wnd_proc),
                cbClsExtra: 0,
                cbWndExtra: 0,
                hInstance: instance,
                hIcon: big,
                hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
                hbrBackground: CreateSolidBrush(0x001B1614),
                lpszMenuName: std::ptr::null(),
                lpszClassName: w!("NisliWindow"),
            };
            RegisterClassW(&class);
        });
        let [x, y, w, h] = spot.unwrap_or([CW_USEDEFAULT, CW_USEDEFAULT, 1400, 880]);
        let hwnd = CreateWindowExW(
            0,
            w!("NisliWindow"),
            w!("Nisli"),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            x,
            y,
            w,
            h,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        SendMessageW(hwnd, WM_SETICON, 1, big as LPARAM);
        SendMessageW(hwnd, WM_SETICON, 0, small as LPARAM);
        let bar = strip::create(hwnd);
        let over = overlay::create(hwnd);
        tip::create();
        paint::add(hwnd, bar, over);
        paint::icon(strip::MARK, 256, 256, include_bytes!("../assets/mark.rgba").to_vec());
        let mark = include_bytes!("../assets/mark.rgba");
        let (mut dot, mut ring) = (Vec::with_capacity(65536), Vec::with_capacity(65536));
        for p in mark.chunks(4) {
            let warm = p[0] as i32 > p[2] as i32 + 40;
            dot.push(if warm { p[3] } else { 0 });
            ring.push(if warm { 0 } else { p[3] });
        }
        paint::mask_icon(strip::MARK_DOT, 256, 256, &dot);
        paint::mask_icon(strip::MARK_RING, 256, 256, &ring);
        SHELLS.with(|s| {
            s.borrow_mut().push(Shell {
                hwnd,
                strip: bar,
                over,
                tabs: Vec::new(),
                active: 0,
                closing: false,
                carry: false,
                sizing: false,
                showing: None,
                mark: None,
                private,
                spaces: vec![Space { name: "Main".to_string(), icon: "house".to_string(), tilt: 0.0, tabs: Vec::new(), active: 0, left: Instant::now() }],
                space: 0,
                other: None,
                ratio: 0.5,
                glide: Vec::new(),
                glide_at: Instant::now(),
                side: false,
                zoom: 100,
            })
        });
        FRONT.with(|f| {
            if f.get().is_null() {
                f.set(hwnd);
            }
        });
        let dark: i32 = 1;
        let rim: u32 = 0x00241F1C;
        DwmSetWindowAttribute(hwnd, 20, (&dark as *const i32).cast(), 4);
        DwmSetWindowAttribute(hwnd, 34, (&rim as *const u32).cast(), 4);
        SetWindowPos(hwnd, std::ptr::null_mut(), 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        SetTimer(hwnd, 7, 15000, None);
        SetTimer(hwnd, 8, 2500, None);
        SetTimer(hwnd, 11, 300, None);
        if common(|c| c.quiet) && windows().len() == 1 {
            BEFORE.with(|b| b.set(GetForegroundWindow()));
            SetTimer(hwnd, 9, 100, None);
        }
        let _scope = enter(hwnd);
        layout(hwnd);
        hwnd
    }
}

fn measure() {
    let me = unsafe { GetCurrentProcessId() };
    let mut total: u64 = 0;
    let mut spent: u64 = 0;
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap.is_null() || snap as isize == -1 {
            return;
        }
        let mut entry: PROCESSENTRY32W = std::mem::zeroed();
        entry.dwSize = std::mem::size_of::<PROCESSENTRY32W>() as u32;
        let mut more = Process32FirstW(snap, &mut entry);
        while more != 0 {
            if entry.th32ProcessID == me || entry.th32ParentProcessID == me {
                let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, entry.th32ProcessID);
                if !process.is_null() {
                    let mut info: PROCESS_MEMORY_COUNTERS_EX2 = std::mem::zeroed();
                    info.cb = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
                    if K32GetProcessMemoryInfo(process, (&mut info as *mut PROCESS_MEMORY_COUNTERS_EX2).cast::<PROCESS_MEMORY_COUNTERS>(), info.cb) != 0 {
                        total += info.PrivateWorkingSetSize as u64;
                    } else {
                        let mut old: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
                        if K32GetProcessMemoryInfo(process, &mut old, std::mem::size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0 {
                            total += old.WorkingSetSize as u64;
                        }
                    }
                    let mut times: [FILETIME; 4] = std::mem::zeroed();
                    let (a, rest) = times.split_at_mut(1);
                    let (b, rest) = rest.split_at_mut(1);
                    let (c, d) = rest.split_at_mut(1);
                    if GetProcessTimes(process, &mut a[0], &mut b[0], &mut c[0], &mut d[0]) != 0 {
                        for t in [&c[0], &d[0]] {
                            spent += ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
                        }
                    }
                    windows_sys::Win32::Foundation::CloseHandle(process);
                }
            }
            more = Process32NextW(snap, &mut entry);
        }
        windows_sys::Win32::Foundation::CloseHandle(snap);
    }
    let mb = (total / (1024 * 1024)) as u32;
    let now = Instant::now();
    if let Some((before, when)) = SPENT.with(|s| s.replace(Some((spent, now)))) {
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
        let wall = now.duration_since(when).as_secs_f32().max(0.1) * 1.0e7 * cores;
        CPU.with(|c| c.set((spent.saturating_sub(before) as f32 / wall * 100.0).clamp(0.0, 100.0)));
    }
    if MEMORY.with(|m| m.replace(mb)) != mb {
        for hwnd in windows().into_iter().filter(|h| unsafe { IsIconic(*h) } == 0) {
            let _scope = enter(hwnd);
            strip::refresh();
        }
    }
    let limit = store::limit();
    if limit > 0 && mb > limit {
        shed();
    }
    for hwnd in windows() {
        let _scope = enter(hwnd);
        overlay::tick();
    }
}

fn shed() {
    let hard = limit::flag("ram_hard");
    let oldest = SHELLS.with(|s| {
        s.borrow()
            .iter()
            .filter(|s| !s.closing)
            .flat_map(|s| {
                let hidden = s.spaces.iter().enumerate().filter(|(n, _)| *n != s.space).flat_map(move |(n, sp)| {
                    sp.tabs.iter().enumerate().filter(move |(_, t)| (!t.pinned || hard) && t.browser.is_some()).map(move |(i, t)| (s.hwnd, Some(n), i, t.last))
                });
                s.tabs
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| *i != s.active && (!t.pinned || hard) && t.browser.is_some() && s.other != Some(t.id))
                    .map(|(i, t)| (s.hwnd, None, i, t.last))
                    .chain(hidden)
            })
            .min_by_key(|(_, space, _, last)| (space.is_none(), *last))
    });
    if let Some((hwnd, space, index, _)) = oldest {
        {
            let _scope = enter(hwnd);
            match space {
                Some(n) => {
                    let gone = with(|s| {
                        let t = s.spaces.get_mut(n)?.tabs.get_mut(index)?;
                        let browser = t.browser.take()?;
                        t.asleep = true;
                        t.loading = false;
                        t.watch = None;
                        t.asked = None;
                        Some(browser)
                    })
                    .flatten();
                    if let Some(host) = gone.and_then(|b| b.host()) {
                        host.close_browser(1);
                        refresh();
                    }
                }
                None => sleep(index),
            }
        }
        say(&format!("1 tab put to sleep to stay under {:.1} GB", store::limit() as f32 / 1024.0));
    }
}

pub fn sleep_others() {
    let count = with(|s| s.tabs.len()).unwrap_or(0);
    let mut slept = 0;
    for index in 0..count {
        if with(|s| index != s.active && s.tabs.get(index).is_some_and(|t| !t.pinned && t.browser.is_some() && s.other != Some(t.id))).unwrap_or(false) {
            sleep(index);
            slept += 1;
        }
    }
    overlay::toast(&match slept {
        0 => "Every other tab is already asleep".to_string(),
        1 => "1 tab put to sleep".to_string(),
        n => format!("{n} tabs put to sleep"),
    });
}

pub fn awake() -> Vec<(u32, String, String, u64)> {
    with(|s| {
        let mut list: Vec<&Tab> = s.tabs.iter().enumerate().filter(|(i, t)| *i != s.active && s.other != Some(t.id) && t.browser.is_some()).map(|(_, t)| t).collect();
        list.sort_by_key(|t| t.last);
        list.into_iter().take(5).map(|t| (t.id, if t.title.is_empty() { t.url.clone() } else { t.title.clone() }, store::host(&t.url), t.icon)).collect()
    })
    .unwrap_or_default()
}

pub fn sleep_id(id: u32) {
    if let Some(index) = index_of(id) {
        sleep(index);
    }
}

pub fn load() -> (u32, f32) {
    (MEMORY.with(|m| m.get()), CPU.with(|c| c.get()))
}

fn reveal(hwnd: HWND, max: bool) {
    let quiet = common(|c| c.quiet);
    unsafe { ShowWindow(hwnd, if quiet { SW_SHOWNOACTIVATE } else if max { SW_SHOWMAXIMIZED } else { SW_SHOW }) };
}

fn placement(hwnd: HWND) -> ([i32; 4], bool) {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    let mut place: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
    place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
    unsafe { GetWindowPlacement(hwnd, &mut place) };
    let rc = place.rcNormalPosition;
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    unsafe { GetMonitorInfoW(MonitorFromRect(&rc, MONITOR_DEFAULTTONEAREST), &mut info) };
    let (dx, dy) = (info.rcWork.left - info.rcMonitor.left, info.rcWork.top - info.rcMonitor.top);
    let max = place.showCmd == SW_SHOWMAXIMIZED as u32 || (place.showCmd == SW_SHOWMINIMIZED as u32 && place.flags & WPF_RESTORETOMAXIMIZED != 0);
    ([rc.left + dx, rc.top + dy, rc.right - rc.left, rc.bottom - rc.top], max)
}

fn rest(hwnd: HWND) -> [i32; 4] {
    if unsafe { IsZoomed(hwnd) != 0 || IsIconic(hwnd) != 0 } {
        return placement(hwnd).0;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    unsafe { GetWindowRect(hwnd, &mut rc) };
    [rc.left, rc.top, rc.right - rc.left, rc.bottom - rc.top]
}

fn cascade() -> Option<[i32; 4]> {
    let from = window();
    if from.is_null() {
        return None;
    }
    let at = rest(from);
    let step = (36.0 * scale(from)) as i32;
    Some([at[0] + step, at[1] + step, at[2], at[3]])
}

fn on_screen(at: &[i32; 4]) -> bool {
    let rc = RECT { left: at[0], top: at[1], right: at[0] + at[2], bottom: at[1] + at[3] };
    at[2] >= 400 && at[3] >= 300 && !unsafe { MonitorFromRect(&rc, 0) }.is_null()
}

fn panes(s: &Shell) -> Vec<(usize, Rect)> {
    let rc = crate::devtools::carve(s.hwnd, content(s.hwnd), scale(s.hwnd));
    let other = s.other.and_then(|id| s.tabs.iter().position(|t| t.id == id)).filter(|i| *i != s.active);
    match other {
        Some(o) => {
            let k = scale(s.hwnd);
            let (pad, bar, gap) = ((6.0 * k).round() as i32, (34.0 * k).round() as i32, (8.0 * k).round() as i32);
            let rc = Rect { x: rc.x + pad, y: rc.y + bar, width: (rc.width - pad * 2).max(2), height: (rc.height - bar - pad).max(1) };
            let lw = (((rc.width - gap) as f32) * s.ratio) as i32;
            let left = Rect { x: rc.x, y: rc.y, width: lw.max(1), height: rc.height };
            let right = Rect { x: rc.x + lw + gap, y: rc.y, width: (rc.width - lw - gap).max(1), height: rc.height };
            if s.side { vec![(o, left), (s.active, right)] } else { vec![(s.active, left), (o, right)] }
        }
        None => vec![(s.active, rc)],
    }
}

fn arrange() {
    let Some((shown, hide)) = with(|s| {
        let list = panes(s);
        let child = |i: usize| s.tabs.get(i).and_then(|t| t.browser.as_ref().map(handle)).unwrap_or(std::ptr::null_mut());
        let left = (1.0 - (s.glide_at.elapsed().as_secs_f32() / glide_span()).min(1.0)).powi(3);
        let shown: Vec<(HWND, Rect)> = list
            .iter()
            .map(|(i, rc)| {
                let mut rc = rc.clone();
                if let Some(g) = s.tabs.get(*i).and_then(|t| s.glide.iter().find(|g| g.0 == t.id)) {
                    rc.x += (g.1 * left) as i32;
                }
                (child(*i), rc)
            })
            .collect();
        let hide: Vec<HWND> = s
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, _)| !list.iter().any(|(p, _)| p == i))
            .filter_map(|(_, t)| t.browser.as_ref().map(handle))
            .collect();
        (shown, hide)
    }) else {
        return;
    };
    unsafe {
        for child in hide {
            if !child.is_null() {
                ShowWindow(child, SW_HIDE);
            }
        }
        for (child, rc) in shown {
            if !child.is_null() {
                SetWindowPos(child, HWND_TOP, rc.x, rc.y, rc.width, rc.height, SWP_SHOWWINDOW);
            }
        }
    }
    crate::devtools::place(window());
}

pub fn reflow() {
    arrange();
    overlay::mask();
    strip::refresh();
}

pub fn dpi(hwnd: HWND) -> f32 {
    scale(hwnd)
}

pub fn content_rect(hwnd: HWND) -> Rect {
    content(hwnd)
}

pub fn browser_of(bid: i32) -> Option<Browser> {
    if bid < 0 {
        return None;
    }
    SHELLS.with(|s| s.borrow().iter().flat_map(|w| w.tabs.iter()).find_map(|t| t.browser.as_ref().filter(|b| b.identifier() == bid).cloned()))
}

pub fn active_target() -> Option<(i32, String, String, bool, Option<String>)> {
    with(|s| s.tabs.get(s.active).map(|t| (t.bid(), t.url.clone(), t.title.clone(), t.browser.is_some() && !t.own() && !t.asleep, t.proxy.clone()))).flatten()
}

pub fn spawn_dev(url: &str, mut client: Client) -> Option<Browser> {
    let info = child_info();
    MAKING.with(|m| m.set(true));
    let browser = browser_host_create_browser_sync(Some(&info), Some(&mut client), Some(&CefString::from(url)), Some(&BrowserSettings::default()), None, None);
    MAKING.with(|m| m.set(false));
    browser
}

fn proxy_context(server: &str) -> Result<RequestContext, String> {
    let ctx = request_context_create_context(Some(&RequestContextSettings::default()), None).ok_or("Could not start a separate session")?;
    hush(&ctx);
    let mut dict = dictionary_value_create().ok_or("Could not set the proxy")?;
    dict.set_string(Some(&CefString::from("mode")), Some(&CefString::from("fixed_servers")));
    dict.set_string(Some(&CefString::from("server")), Some(&CefString::from(server)));
    let mut value = value_create().ok_or("Could not set the proxy")?;
    value.set_dictionary(Some(&mut dict));
    let mut why = CefString::from("");
    if ctx.set_preference(Some(&CefString::from("proxy")), Some(&mut value), Some(&mut why)) == 0 {
        return Err(format!("The proxy setting was refused: {why}"));
    }
    let mut value = value_create().ok_or("Could not set the proxy")?;
    value.set_string(Some(&CefString::from("disable_non_proxied_udp")));
    if ctx.set_preference(Some(&CefString::from("webrtc.ip_handling_policy")), Some(&mut value), Some(&mut why)) == 0 {
        return Err(format!("WebRTC could not be limited to the proxy: {why}"));
    }
    Ok(ctx)
}

pub fn proxy_tab(server: &str) -> Result<(), String> {
    let (url, old, private) = with(|s| s.tabs.get(s.active).map(|t| (t.url.clone(), t.browser.clone(), s.private))).flatten().ok_or("There is no tab to route")?;
    if url.is_empty() || url.starts_with("nisli:") {
        return Err("Open a site in this tab first".into());
    }
    let ctx = if server.is_empty() {
        if private { private_context() } else { None }
    } else {
        Some(proxy_context(server)?)
    };
    let browser = spawn_in(&url, ctx).ok_or("Could not reopen the tab")?;
    with(|s| {
        if let Some(t) = s.tabs.get_mut(s.active) {
            if let Some(host) = browser.host().filter(|_| t.muted) {
                host.set_audio_muted(1);
            }
            t.browser = Some(browser);
            t.proxy = (!server.is_empty()).then(|| server.to_string());
            t.loading = true;
        }
    });
    if let Some(host) = old.and_then(|b| b.host()) {
        host.close_browser(1);
    }
    arrange();
    refresh();
    Ok(())
}

fn glide_span() -> f32 {
    0.26 * paint::pace().clamp(0.4, 2.0)
}

fn glide(list: Vec<(u32, f32)>) {
    let hwnd = with(|s| {
        s.glide = list;
        s.glide_at = Instant::now();
        s.hwnd
    });
    if let Some(hwnd) = hwnd {
        unsafe { SetTimer(hwnd, 10, 8, None) };
    }
}

pub fn zoom(by: i32) {
    let command = match by {
        1 => sys::cef_zoom_command_t::CEF_ZOOM_COMMAND_IN,
        -1 => sys::cef_zoom_command_t::CEF_ZOOM_COMMAND_OUT,
        _ => sys::cef_zoom_command_t::CEF_ZOOM_COMMAND_RESET,
    };
    if let Some(host) = current().and_then(|b| b.host()) {
        host.zoom(ZoomCommand::from(command));
    }
}

fn zoom_of(s: &Shell) -> i32 {
    s.tabs
        .get(s.active)
        .and_then(|t| t.browser.as_ref())
        .and_then(|b| b.host())
        .map(|h| (1.2f64.powf(h.zoom_level()) * 100.0).round() as i32)
        .unwrap_or(100)
}

fn layout(hwnd: HWND) {
    let Some(bar) = with(|s| s.strip) else {
        return;
    };
    let (w, h) = client(hwnd);
    let t0 = Instant::now();
    unsafe { SetWindowPos(bar, HWND_BOTTOM, 0, 0, w, h, SWP_NOACTIVATE) };
    let t1 = Instant::now();
    arrange();
    let t2 = Instant::now();
    overlay::place();
    let t3 = Instant::now();
    strip::refresh();
    let t4 = Instant::now();
    overlay::relayout();
    if cfg!(debug_assertions) && std::env::var_os("NISLI_PROF").is_some() {
        println!("layout bar={:?} arrange={:?} place={:?} strip={:?} panel={:?}", t1 - t0, t2 - t1, t3 - t2, t4 - t3, t4.elapsed());
    }
}

pub fn cards() -> Vec<([i32; 4], i32, bool)> {
    with(|s| {
        let list = panes(s);
        if list.len() < 2 {
            return Vec::new();
        }
        let r = 0;
        list.into_iter().filter(|(i, _)| s.tabs.get(*i).is_some_and(|t| !t.bare())).map(|(i, rc)| ([rc.x, rc.y, rc.width, rc.height], r, i == s.active)).collect()
    })
    .unwrap_or_default()
}

pub fn pane_act(pane: usize, act: u8) {
    let list = with(|s| panes(s).into_iter().map(|(i, _)| i).collect::<Vec<_>>()).unwrap_or_default();
    if list.len() < 2 {
        return;
    }
    let pane = pane.min(1);
    match act {
        0 => {
            activate(list[pane]);
            overlay::open_address();
        }
        1 => {
            let was: Vec<(u32, i32)> = with(|s| panes(s).iter().filter_map(|(i, rc)| s.tabs.get(*i).map(|t| (t.id, rc.x))).collect()).unwrap_or_default();
            with(|s| {
                s.side = !s.side;
                s.ratio = 1.0 - s.ratio;
            });
            let moves = with(|s| panes(s).iter().filter_map(|(i, rc)| s.tabs.get(*i).and_then(|t| was.iter().find(|w| w.0 == t.id).map(|w| (t.id, (w.1 - rc.x) as f32)))).collect::<Vec<_>>()).unwrap_or_default();
            glide(moves);
            arrange();
            overlay::mask();
            refresh();
        }
        _ => {
            let keep = if act == 2 { list[pane] } else { list[1 - pane] };
            with(|s| s.other = None);
            activate(keep);
        }
    }
}

pub fn even_split() {
    with(|s| s.ratio = 0.5);
    arrange();
    overlay::mask();
    strip::refresh();
}

pub fn toggle_split() {
    let wake = with(|s| {
        if s.other.take().is_some() {
            return None;
        }
        if s.tabs.get(s.active).is_none_or(|t| t.bare()) {
            return None;
        }
        let pick = s.tabs.iter().enumerate().filter(|(i, t)| *i != s.active && !t.bare()).max_by_key(|(_, t)| t.last).map(|(i, _)| i);
        let Some(pick) = pick else {
            return Some(usize::MAX);
        };
        s.other = Some(s.tabs[pick].id);
        s.side = false;
        Some(pick)
    })
    .flatten();
    if wake == Some(usize::MAX) {
        return overlay::toast("Open another page to split with");
    }
    finish_split(wake);
}

pub fn split_with(index: usize) {
    let wake = with(|s| {
        if index == s.active || s.tabs.get(index).is_none_or(|t| t.bare()) || s.tabs.get(s.active).is_none_or(|t| t.bare()) {
            return None;
        }
        s.other = Some(s.tabs[index].id);
        s.side = false;
        Some(index)
    })
    .flatten();
    finish_split(wake);
}

fn finish_split(wake: Option<usize>) {
    if let Some(index) = wake {
        let url = with(|s| s.tabs.get(index).filter(|t| t.asleep).map(|t| t.url.clone())).flatten();
        if let Some(url) = url {
            if let Some(browser) = revive(&url, index) {
                with(|s| {
                    if let Some(t) = s.tabs.get_mut(index) {
                        if let Some(host) = browser.host().filter(|_| t.muted) {
                            host.set_audio_muted(1);
                        }
                        t.browser = Some(browser);
                        t.asleep = false;
                        t.loading = true;
                        t.last = Instant::now();
                    }
                });
            }
        }
    }
    let slide = with(|s| {
        let list = panes(s);
        let other = s.other?;
        let at = list.iter().position(|(i, _)| s.tabs.get(*i).is_some_and(|t| t.id == other))?;
        (list.len() > 1).then(|| vec![(other, if at == 1 { 110.0 } else { -110.0 } * scale(s.hwnd))])
    })
    .flatten();
    if let Some(list) = slide {
        glide(list);
    }
    arrange();
    overlay::mask();
    refresh();
}

pub fn focus_other() {
    if let Some(index) = with(|s| s.other.and_then(|id| s.tabs.iter().position(|t| t.id == id))).flatten() {
        activate(index);
    }
}

pub fn focused(bid: i32) {
    let Some(_scope) = scope_of(bid) else {
        return;
    };
    let index = with(|s| {
        let at = s.tabs.iter().position(|t| t.bid() == bid)?;
        (s.other == Some(s.tabs[at].id)).then_some(at)
    })
    .flatten();
    if let Some(index) = index {
        with(|s| {
            let old = s.tabs.get(s.active).map(|t| t.id);
            s.other = old;
            s.side = !s.side;
            s.active = index;
        });
        refresh();
    }
}

pub fn set_ratio(x: f32) {
    with(|s| {
        let k = scale(s.hwnd);
        let rc = crate::devtools::carve(s.hwnd, content(s.hwnd), k);
        let (pad, gap) = ((6.0 * k).round(), (8.0 * k).round());
        s.ratio = ((x - rc.x as f32 - pad - gap / 2.0) / (rc.width as f32 - pad * 2.0 - gap).max(1.0)).clamp(0.22, 0.78);
    });
    arrange();
    overlay::mask();
    strip::refresh();
}

pub fn view() -> Option<strip::View> {
    with(|s| {
        let (w, h) = client(s.hwnd);
        let tab = s.tabs.get(s.active);
        let list = panes(s);
        let many = list.len() > 1;
        let pane_of = |index: usize| if many { list.iter().position(|(i, _)| *i == index).map(|p| p as u8 + 1).unwrap_or(0) } else { 0 };
        strip::View {
            tabs: s
                .tabs
                .iter()
                .enumerate()
                .map(|(index, t)| strip::TabView {
                    pane: pane_of(index),
                    url: t.url.clone(),
                    id: t.id,
                    title: if t.home() {
                        "New tab".to_string()
                    } else if t.title.is_empty() {
                        t.url.clone()
                    } else {
                        t.title.clone()
                    },
                    loading: t.loading,
                    icon: t.icon,
                    pinned: t.pinned,
                    muted: t.muted,
                    asleep: t.asleep,
                    home: t.home(),
                    other: s.other == Some(t.id),
                    host: store::host(&t.url),
                })
                .collect(),
            active: s.active,
            back: tab.is_some_and(|t| t.back),
            forward: tab.is_some_and(|t| t.forward),
            loading: tab.is_some_and(|t| t.loading),
            home: tab.is_none_or(|t| t.home()),
            url: tab.map(|t| t.url.clone()).unwrap_or_default(),
            width: w as f32,
            height: h as f32,
            scale: scale(s.hwnd),
            maximized: unsafe { IsZoomed(s.hwnd) } != 0,
            spaces: s.spaces.iter().map(|sp| strip::SpaceView { name: sp.name.clone(), icon: sp.icon.clone(), tilt: sp.tilt }).collect(),
            marked: tab.is_some_and(|t| store::is_marked(&t.url)),
            panes: list.iter().map(|(i, rc)| strip::PaneView { tab: *i, rect: [rc.x as f32, rc.y as f32, rc.width as f32, rc.height as f32], lit: many && *i == s.active }).collect(),
            space: s.space,
            mark: s.mark,
            zoom: zoom_of(s),
            asleep: s.tabs.iter().chain(s.spaces.iter().enumerate().filter(|(i, _)| *i != s.space).flat_map(|(_, sp)| sp.tabs.iter())).filter(|t| t.asleep).count(),
            freed: {
                let all = || s.tabs.iter().chain(s.spaces.iter().enumerate().filter(|(i, _)| *i != s.space).flat_map(|(_, sp)| sp.tabs.iter()));
                let asleep = all().filter(|t| t.asleep).count() as u32;
                let awake = all().filter(|t| t.browser.is_some()).count() as u32;
                let each = if awake > 0 { (MEMORY.with(|m| m.get()).saturating_sub(200) / awake).clamp(50, 420) } else { 150 };
                asleep * each
            },
            memory: MEMORY.with(|m| m.get()),
            cpu: CPU.with(|m| m.get()),
            private: s.private,
        }
    })
}

pub struct Brief {
    pub title: String,
    pub url: String,
    pub icon: u64,
    pub active: bool,
}

pub fn briefs() -> Vec<Brief> {
    with(|s| {
        s.tabs
            .iter()
            .enumerate()
            .map(|(i, t)| Brief {
                title: if t.home() {
                    "New tab".to_string()
                } else if t.title.is_empty() {
                    t.url.clone()
                } else {
                    t.title.clone()
                },
                url: t.url.clone(),
                icon: t.icon,
                active: i == s.active,
            })
            .collect()
    })
    .unwrap_or_default()
}

pub fn address() -> String {
    with(|s| s.tabs.get(s.active).map(|t| t.url.clone())).flatten().unwrap_or_default()
}

pub fn active() -> usize {
    with(|s| s.active).unwrap_or(0)
}

pub fn flags(index: usize) -> (bool, bool) {
    with(|s| s.tabs.get(index).map(|t| (t.pinned, t.muted))).flatten().unwrap_or((false, false))
}

pub fn index_of(id: u32) -> Option<usize> {
    with(|s| s.tabs.iter().position(|t| t.id == id)).flatten()
}

pub fn id_of(index: usize) -> Option<u32> {
    with(|s| s.tabs.get(index).map(|t| t.id)).flatten()
}

pub fn overlay() -> HWND {
    with(|s| s.over).unwrap_or(std::ptr::null_mut())
}

pub fn count() -> usize {
    with(|s| s.tabs.len()).unwrap_or(0)
}

pub fn shy() -> bool {
    if !common(|c| c.quiet) || (cfg!(debug_assertions) && std::env::var_os("NISLI_FORCE_FOCUS").is_some()) {
        return false;
    }
    let front = unsafe { GetAncestor(GetForegroundWindow(), GA_ROOTOWNER) };
    !SHELLS.with(|s| s.borrow().iter().any(|s| s.hwnd == front))
}

pub fn focus_page() {
    if shy() {
        return;
    }
    match current().and_then(|b| b.host()) {
        Some(host) => host.set_focus(1),
        None => unsafe {
            SetFocus(window());
        },
    }
}

pub fn child_info() -> WindowInfo {
    let hwnd = window();
    WindowInfo { runtime_style: RuntimeStyle::CHROME, ..Default::default() }
        .set_as_child(sys::HWND(hwnd.cast()), &content(hwnd))
}

fn spawn(url: &str) -> Option<Browser> {
    spawn_in(url, if with(|s| s.private).unwrap_or(false) { private_context() } else { None })
}

fn revive(url: &str, index: usize) -> Option<Browser> {
    match with(|s| s.tabs.get(index).and_then(|t| t.proxy.clone())).flatten() {
        Some(server) => spawn_in(url, Some(proxy_context(&server).ok()?)),
        None => spawn(url),
    }
}

fn spawn_in(url: &str, mut ctx: Option<RequestContext>) -> Option<Browser> {
    let info = child_info();
    let mut client = engine::client();
    MAKING.with(|m| m.set(true));
    let browser = browser_host_create_browser_sync(
        Some(&info),
        Some(&mut client),
        Some(&CefString::from(url)),
        Some(&BrowserSettings { chrome_zoom_bubble: State::from(sys::cef_state_t::STATE_DISABLED), ..Default::default() }),
        None,
        ctx.as_mut(),
    );
    MAKING.with(|m| m.set(false));
    if let (Some(rate), Some(host)) = (limit::net_rate(), browser.as_ref().and_then(|b| b.host())) {
        choke(&host, Some(rate));
    }
    browser
}

fn insert(tab: Tab) -> usize {
    with(|s| {
        let at = if s.tabs.is_empty() { 0 } else { (s.active + 1).max(s.tabs.iter().filter(|t| t.pinned).count()).min(s.tabs.len()) };
        s.tabs.insert(at, tab);
        at
    })
    .unwrap_or(0)
}

fn fresh() -> u32 {
    common(|c| {
        c.next += 1;
        c.next
    })
}

pub fn new_tab() {
    let at = insert(blank(fresh()));
    activate(at);
    fetch_icons();
}

pub fn open(url: &str) {
    if url.starts_with("nisli://") {
        crate::panel::from_url(url);
        return open_settings();
    }
    let Some(browser) = spawn(url) else {
        return;
    };
    let mut tab = blank(fresh());
    tab.browser = Some(browser);
    tab.url = url.to_string();
    tab.loading = true;
    let at = insert(tab);
    activate(at);
    fetch_icons();
}

pub fn quit_all() {
    store::save_visits();
    common(|c| c.stale = true);
    save_session();
    common(|c| c.quitting = true);
    for hwnd in windows() {
        unsafe { PostMessageW(hwnd, WM_CLOSE, 0, 0) };
    }
}

pub fn open_back(url: &str) {
    let Some(browser) = spawn(url) else {
        return;
    };
    let child = handle(&browser);
    if !child.is_null() {
        unsafe { ShowWindow(child, SW_HIDE) };
    }
    let mut tab = blank(fresh());
    tab.browser = Some(browser);
    tab.url = url.to_string();
    tab.loading = true;
    insert(tab);
    refresh();
    fetch_icons();
}

pub fn open_window(url: &str, private: bool) {
    if private {
        new_private();
    } else {
        new_window();
    }
    in_newest(|| navigate(url));
}

pub fn navigate(url: &str) {
    if url.starts_with("nisli://") {
        crate::panel::from_url(url);
        return open_settings();
    }
    let state = with(|s| s.tabs.get(s.active).map(|t| t.browser.clone()));
    match state.flatten() {
        Some(Some(browser)) => {
            if let Some(frame) = browser.main_frame() {
                frame.load_url(Some(&CefString::from(url)));
            }
            focus_page();
        }
        Some(None) => {
            let Some(browser) = with(|s| s.active).and_then(|at| revive(url, at)) else {
                return;
            };
            let at = with(|s| {
                if let Some(t) = s.tabs.get_mut(s.active) {
                    if t.own() {
                        t.title.clear();
                    }
                    if let Some(host) = browser.host().filter(|_| t.muted) {
                        host.set_audio_muted(1);
                    }
                    t.browser = Some(browser);
                    t.url = url.to_string();
                    t.loading = true;
                    t.asleep = false;
                }
                s.active
            })
            .unwrap_or(0);
            activate(at);
            fetch_icons();
        }
        None => open(url),
    }
}

pub fn attach(browser: Browser) {
    if MAKING.with(|m| m.get()) {
        return;
    }
    if let (Some(rate), Some(host)) = (limit::net_rate(), browser.host()) {
        choke(&host, Some(rate));
    }
    let root = unsafe { GetAncestor(handle(&browser), GA_ROOT) };
    if windows().contains(&root) {
        let _scope = enter(root);
        let mut tab = blank(fresh());
        tab.browser = Some(browser);
        tab.loading = true;
        let at = insert(tab);
        activate(at);
    } else {
        common(|c| c.strays.push(browser));
        unsafe { ShowWindow(root, SW_HIDE) };
    }
}

fn adopt(bid: i32, url: &str) -> bool {
    let known = common(|c| c.strays.iter().any(|b| b.identifier() == bid));
    if !known || url.is_empty() || url == "about:blank" {
        return known;
    }
    let stray = common(|c| {
        let i = c.strays.iter().position(|b| b.identifier() == bid)?;
        Some(c.strays.remove(i))
    });
    let Some(stray) = stray else {
        return false;
    };
    unsafe { ShowWindow(GetAncestor(handle(&stray), GA_ROOT), SW_HIDE) };
    if !url.starts_with("chrome://new-tab-page") && !url.starts_with("chrome://newtab") {
        open(url);
    }
    if let Some(host) = stray.host() {
        host.close_browser(1);
    }
    true
}

fn anchor() -> (i32, i32, f32) {
    let hwnd = window();
    let k = scale(hwnd);
    let (w, _) = client(hwnd);
    let mut corner = POINT { x: w, y: strip::top(k) };
    unsafe { ClientToScreen(hwnd, &mut corner) };
    (corner.x - (8.0 * k) as i32, corner.y + (4.0 * k) as i32, k)
}

pub fn popup(url: &str) {
    close_panels();
    let hwnd = window();
    let (right, top, k) = anchor();
    let (w, h) = ((360.0 * k) as i32, (480.0 * k) as i32);
    let info = WindowInfo {
        runtime_style: RuntimeStyle::ALLOY,
        parent_window: sys::HWND(hwnd.cast()),
        style: WS_POPUP | WS_VISIBLE | WS_CLIPCHILDREN,
        bounds: Rect { x: right - w, y: top, width: w, height: h },
        ..Default::default()
    };
    let mut client = engine::side_client();
    browser_host_create_browser(
        Some(&info),
        Some(&mut client),
        Some(&CefString::from(url)),
        Some(&BrowserSettings::default()),
        None,
        None,
    );
}

pub fn panel_opened(browser: Browser) {
    if let Some(host) = browser.host() {
        host.set_auto_resize_enabled(1, Some(&Size { width: 120, height: 60 }), Some(&Size { width: 800, height: 600 }));
    }
    common(|c| c.panels.push(browser));
}

pub fn panel_closed(bid: i32) {
    common(|c| c.panels.retain(|b| b.identifier() != bid));
}

pub fn panel_sized(browser: &Browser, width: i32, height: i32) {
    let (right, top, k) = anchor();
    let (w, h) = ((width as f32 * k).ceil() as i32, (height as f32 * k).ceil() as i32);
    let root = unsafe { GetAncestor(handle(browser), GA_ROOT) };
    if !root.is_null() {
        unsafe { SetWindowPos(root, std::ptr::null_mut(), right - w, top, w, h, SWP_NOZORDER | SWP_NOACTIVATE) };
    }
}

fn close_panels() {
    let panels = common(|c| c.panels.clone());
    for panel in panels {
        if let Some(host) = panel.host() {
            host.close_browser(1);
        }
    }
}

pub fn raise() {
    let hwnd = window();
    if !hwnd.is_null() && !common(|c| c.quiet) {
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            }
            SetForegroundWindow(hwnd);
        }
    }
}

fn dropped(index: usize) {
    common(|c| c.stale = true);
    let done = with(|s| {
        let mut gone = None;
        if index < s.tabs.len() {
            let was_active = index == s.active;
            let tab = s.tabs.remove(index);
            if s.other == Some(tab.id) {
                s.other = None;
            }
            if tab.url.starts_with("http") {
                gone = Some(tab.url);
            }
            if s.active >= s.tabs.len() {
                s.active = s.tabs.len().saturating_sub(1);
            } else if index < s.active {
                s.active -= 1;
            }
            if was_active {
                if let Some(at) = s.other.take().and_then(|id| s.tabs.iter().position(|t| t.id == id)) {
                    s.active = at;
                }
            }
        }
        (s.tabs.is_empty(), s.closing, s.hwnd, s.active, gone)
    });
    let Some((empty, closing, hwnd, active, gone)) = done else {
        return;
    };
    if let Some(url) = gone.filter(|_| with(|s| s.private) != Some(true)) {
        common(|c| c.closed.push(url));
    }
    if empty && closing {
        unsafe { PostMessageW(hwnd, FINISH, 0, 0) };
    } else if empty {
        new_tab();
    } else {
        activate(active);
    }
}

pub fn detach(bid: i32) {
    common(|c| {
        c.strays.retain(|b| b.identifier() != bid);
        if c.helper.as_ref().is_some_and(|b| b.identifier() == bid) {
            c.helper = None;
        }
        if c.steward.as_ref().is_some_and(|b| b.identifier() == bid) {
            c.steward = None;
            c.ward = None;
            c.ready = false;
        }
    });
    let Some(_scope) = scope_of(bid) else {
        SHELLS.with(|s| {
            for shell in s.borrow_mut().iter_mut() {
                for space in shell.spaces.iter_mut() {
                    space.tabs.retain(|t| t.bid() != bid);
                    space.active = space.active.min(space.tabs.len().saturating_sub(1));
                }
            }
        });
        return;
    };
    if let Some(index) = with(|s| s.tabs.iter().position(|t| t.bid() == bid)).flatten() {
        dropped(index);
    }
}

fn lift(index: usize) -> Option<Tab> {
    let (tab, next) = with(|s| {
        if index >= s.tabs.len() || s.tabs.len() < 2 {
            return None;
        }
        let tab = s.tabs.remove(index);
        if s.other == Some(tab.id) {
            s.other = None;
        }
        if s.active >= s.tabs.len() {
            s.active = s.tabs.len() - 1;
        } else if index < s.active {
            s.active -= 1;
        }
        Some((tab, s.active))
    })
    .flatten()?;
    if let Some(child) = tab.browser.as_ref().map(handle).filter(|c| !c.is_null()) {
        unsafe { ShowWindow(child, SW_HIDE) };
    }
    activate(next);
    Some(tab)
}

fn land(to: HWND, tabs: Vec<Tab>, slot: Option<usize>, keep: Option<u32>) {
    let _scope = enter(to);
    for tab in &tabs {
        if let Some(child) = tab.browser.as_ref().map(handle).filter(|c| !c.is_null()) {
            unsafe {
                ShowWindow(child, SW_HIDE);
                SetParent(child, to);
            }
        }
    }
    let keep = keep.or(tabs.first().map(|t| t.id));
    with(|s| {
        let pins = s.tabs.iter().filter(|t| t.pinned).count();
        let mut at = slot.unwrap_or(s.tabs.len()).clamp(pins, s.tabs.len());
        for mut tab in tabs {
            tab.pinned = false;
            tab.last = Instant::now();
            s.tabs.insert(at, tab);
            at += 1;
        }
    });
    common(|c| c.stale = true);
    let index = with(|s| s.tabs.iter().position(|t| Some(t.id) == keep)).flatten().unwrap_or(0);
    activate(index);
}

pub fn new_window() {
    let hwnd = make(cascade(), false);
    {
        let _scope = enter(hwnd);
        new_tab();
    }
    reveal(hwnd, false);
}

pub fn new_private() {
    let hwnd = make(cascade(), true);
    {
        let _scope = enter(hwnd);
        paint::tilt(80.0);
        with(|s| s.spaces[0].name = "Private".to_string());
        new_tab();
    }
    reveal(hwnd, false);
    let _scope = enter(hwnd);
    overlay::toast("Private window. Nothing here is kept after you close it.");
}

pub fn active_host() -> String {
    with(|s| s.tabs.get(s.active).filter(|t| t.url.starts_with("http")).map(|t| store::host(&t.url))).flatten().unwrap_or_default()
}

pub fn active_browser_host() -> Option<BrowserHost> {
    current().and_then(|b| b.host())
}

pub fn script(code: &str) {
    if let Some(frame) = current().and_then(|b| b.main_frame()) {
        frame.execute_java_script(Some(&CefString::from(code)), None, 0);
    }
}

pub fn in_newest(f: impl FnOnce()) {
    if let Some(hwnd) = windows().last().copied() {
        let _scope = enter(hwnd);
        f();
    }
}

pub fn private_bid(bid: i32) -> bool {
    bid >= 0 && SHELLS.with(|s| s.borrow().iter().any(|s| s.private && s.tabs.iter().any(|t| t.bid() == bid)))
}

pub fn is_private() -> bool {
    with(|s| s.private).unwrap_or(false)
}

pub fn hush(ctx: &RequestContext) {
    for name in [
        "credentials_enable_service",
        "credentials_enable_autosignin",
        "profile.password_manager_leak_detection",
        "safebrowsing.enabled",
        "safebrowsing.scout_reporting_enabled",
        "alternate_error_pages.enabled",
        "search.suggest_enabled",
        "translate.enabled",
        "url_keyed_anonymized_data_collection.enabled",
        "spellcheck.use_spelling_service",
        "privacy_sandbox.m1.topics_enabled",
        "privacy_sandbox.m1.fledge_enabled",
        "privacy_sandbox.m1.ad_measurement_enabled",
        "domain_reliability.allowed_by_policy",
        "enable_a_ping",
        "media_router.enable_media_router",
    ] {
        let key = CefString::from(name);
        if ctx.can_set_preference(Some(&key)) == 0 {
            continue;
        }
        if let Some(mut value) = value_create() {
            value.set_bool(0);
            let mut why = CefString::from("");
            ctx.set_preference(Some(&key), Some(&mut value), Some(&mut why));
        }
    }
}

fn private_context() -> Option<RequestContext> {
    if let Some(ctx) = common(|c| c.ctx.clone()) {
        return Some(ctx);
    }
    let ctx = request_context_create_context(Some(&RequestContextSettings::default()), None)?;
    hush(&ctx);
    common(|c| c.ctx = Some(ctx.clone()));
    Some(ctx)
}

fn choke(host: &BrowserHost, rate: Option<f64>) {
    let switch = json!({ "id": 900000000, "method": if rate.is_some() { "Network.enable" } else { "Network.disable" } });
    if rate.is_some() {
        host.send_dev_tools_message(Some(switch.to_string().as_bytes()));
    }
    let message = json!({
        "id": 900000001,
        "method": "Network.emulateNetworkConditions",
        "params": { "offline": false, "latency": 0, "downloadThroughput": rate.unwrap_or(-1.0), "uploadThroughput": -1 }
    });
    host.send_dev_tools_message(Some(message.to_string().as_bytes()));
    if rate.is_none() && !host.browser().is_some_and(|b| crate::devtools::attached(b.identifier())) {
        host.send_dev_tools_message(Some(switch.to_string().as_bytes()));
    }
}

pub fn throttle() {
    let rate = limit::net_rate();
    let hosts: Vec<BrowserHost> = SHELLS.with(|s| {
        s.borrow()
            .iter()
            .flat_map(|s| s.tabs.iter().chain(s.spaces.iter().flat_map(|sp| sp.tabs.iter())))
            .filter_map(|t| t.browser.as_ref().and_then(|b| b.host()))
            .collect()
    });
    for host in hosts {
        choke(&host, rate);
    }
}

pub fn rechoke(host: &BrowserHost) {
    if let Some(rate) = limit::net_rate() {
        choke(host, Some(rate));
    }
}

pub fn relayout() {
    for hwnd in windows() {
        let _scope = enter(hwnd);
        layout(hwnd);
    }
}

pub fn nudge_ratio(by: f32) {
    let moved = with(|s| {
        if s.other.is_none() {
            return false;
        }
        s.ratio = (s.ratio + by).clamp(0.22, 0.78);
        true
    });
    if moved == Some(true) {
        arrange();
        overlay::mask();
        strip::refresh();
    }
}

pub fn move_out(index: usize) {
    let private = with(|s| s.private).unwrap_or(false);
    let Some(tab) = lift(index) else {
        return;
    };
    let hwnd = make(cascade(), private);
    land(hwnd, vec![tab], None, None);
    reveal(hwnd, false);
}

fn held() -> bool {
    let key = if unsafe { GetSystemMetrics(SM_SWAPBUTTON) } != 0 { 0x02 } else { 0x01 };
    (unsafe { GetAsyncKeyState(key) }) < 0
}

pub fn tear(index: usize, grab: f32, at: POINT) {
    let Some((from, count)) = with(|s| (s.hwnd, s.tabs.len())) else {
        return;
    };
    unsafe { ReleaseCapture() };
    let to = if count < 2 {
        from
    } else {
        let Some(tab) = lift(index) else {
            return;
        };
        let k = scale(from);
        let size = rest(from);
        let mut edge = POINT { x: 0, y: 0 };
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe {
            ClientToScreen(from, &mut edge);
            GetWindowRect(from, &mut rc);
        }
        let x = at.x - (edge.x - rc.left) - (strip::lead(k) + grab) as i32;
        let y = at.y - (edge.y - rc.top) - (20.0 * k) as i32;
        let to = make(Some([x, y, size[2], size[3]]), SHELLS.with(|s| s.borrow().iter().any(|s| s.hwnd == from && s.private)));
        land(to, vec![tab], None, None);
        reveal(to, false);
        to
    };
    if held() {
        SHELLS.with(|s| {
            if let Some(s) = s.borrow_mut().iter_mut().find(|s| s.hwnd == to) {
                s.carry = true;
            }
        });
        let spot = ((at.y as u16 as isize) << 16) | (at.x as u16 as isize);
        unsafe { PostMessageW(to, WM_NCLBUTTONDOWN, HTCAPTION as WPARAM, spot) };
    }
}

fn aim(moving: HWND, at: POINT) -> Option<(HWND, usize)> {
    if SHELLS.with(|s| s.borrow().iter().any(|s| s.hwnd == moving && s.spaces.iter().any(|sp| !sp.tabs.is_empty()))) {
        return None;
    }
    let private = SHELLS.with(|s| s.borrow().iter().any(|s| s.hwnd == moving && s.private));
    let ours: Vec<HWND> = SHELLS.with(|s| s.borrow().iter().filter(|s| !s.closing && s.private == private).map(|s| s.hwnd).collect());
    let all: Vec<HWND> = SHELLS.with(|s| s.borrow().iter().map(|s| s.hwnd).collect());
    let mut next = unsafe { GetWindow(moving, GW_HWNDNEXT) };
    while !next.is_null() {
        let under = next;
        next = unsafe { GetWindow(under, GW_HWNDNEXT) };
        if unsafe { IsWindowVisible(under) == 0 || IsIconic(under) != 0 } {
            continue;
        }
        let owner = unsafe { GetWindow(under, GW_OWNER) };
        if !owner.is_null() && all.contains(&owner) {
            continue;
        }
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        unsafe { GetWindowRect(under, &mut rc) };
        if at.x < rc.left || at.x >= rc.right || at.y < rc.top || at.y >= rc.bottom {
            continue;
        }
        if ours.contains(&under) {
            let mut spot = at;
            unsafe { ScreenToClient(under, &mut spot) };
            let k = scale(under);
            let (w, _) = client(under);
            let _scope = enter(under);
            if !strip::accepts(spot.x as f32, spot.y as f32, w as f32, k) {
                return None;
            }
            return Some((under, strip::slot_at(spot.x as f32, spot.y as f32)));
        }
        if unsafe { GetWindowLongW(under, GWL_EXSTYLE) } as u32 & WS_EX_TRANSPARENT != 0 {
            continue;
        }
        let mut cloaked: u32 = 0;
        unsafe { DwmGetWindowAttribute(under, 14, (&mut cloaked as *mut u32).cast(), 4) };
        if cloaked == 0 {
            return None;
        }
    }
    None
}

fn point_at(target: Option<(HWND, usize)>) {
    let changed: Vec<HWND> = SHELLS.with(|s| {
        s.borrow_mut()
            .iter_mut()
            .filter_map(|s| {
                let want = target.filter(|t| t.0 == s.hwnd).map(|t| t.1);
                (s.mark != want).then(|| {
                    s.mark = want;
                    s.hwnd
                })
            })
            .collect()
    });
    for hwnd in changed {
        let _scope = enter(hwnd);
        strip::refresh();
    }
}

fn orphan(hwnd: HWND) {
    let helper = common(|c| {
        let ours = c.helper.as_ref().is_some_and(|b| unsafe { GetAncestor(handle(b), GA_ROOT) } == hwnd);
        if ours { c.helper.take() } else { None }
    });
    if let Some(host) = helper.and_then(|b| b.host()) {
        host.close_browser(1);
    }
    let steward = common(|c| {
        let ours = c.steward.as_ref().is_some_and(|b| unsafe { GetAncestor(handle(b), GA_ROOT) } == hwnd);
        if ours {
            c.ward = None;
            c.ready = false;
            c.steward.take()
        } else {
            None
        }
    });
    if let Some(host) = steward.and_then(|b| b.host()) {
        host.close_browser(1);
    }
}

fn merge(from: HWND, to: HWND, slot: usize) {
    let taken = SHELLS.with(|s| {
        let mut s = s.borrow_mut();
        let w = s.iter_mut().find(|s| s.hwnd == from)?;
        w.closing = true;
        let keep = w.tabs.get(w.active).map(|t| t.id);
        Some((std::mem::take(&mut w.tabs), keep))
    });
    let Some((tabs, keep)) = taken else {
        return;
    };
    land(to, tabs, Some(slot), keep);
    orphan(from);
    unsafe {
        DestroyWindow(from);
        if !common(|c| c.quiet) {
            SetForegroundWindow(to);
        }
    }
}

pub fn drop_at(moving: HWND, at: POINT) {
    let target = aim(moving, at);
    point_at(None);
    if let Some((to, slot)) = target {
        merge(moving, to, slot);
    }
}

pub fn probe(kind: &str, numbers: &[i32]) {
    let list = windows();
    let pick = |n: i32| list.get((n.max(1) - 1) as usize).copied();
    match (kind, numbers) {
        ("front", [n]) => {
            if let Some(hwnd) = pick(*n) {
                FRONT.with(|f| f.set(hwnd));
            }
        }
        ("aim", [n, x, y]) => {
            if let Some(hwnd) = pick(*n) {
                point_at(aim(hwnd, POINT { x: *x, y: *y }));
            }
        }
        ("drop", [n, x, y]) => {
            if let Some(hwnd) = pick(*n) {
                drop_at(hwnd, POINT { x: *x, y: *y });
            }
        }
        _ => {}
    }
}

pub fn activate(index: usize) {
    overlay::end_find();
    let wake = with(|s| {
        let now = Instant::now();
        let before = s.active;
        if let Some(t) = s.tabs.get_mut(before) {
            t.last = now;
        }
        let t = s.tabs.get_mut(index)?;
        t.last = now;
        t.asleep.then(|| t.url.clone())
    })
    .flatten();
    if let Some(url) = wake {
        if let Some(browser) = revive(&url, index) {
            with(|s| {
                if let Some(t) = s.tabs.get_mut(index) {
                    if t.muted {
                        if let Some(host) = browser.host() {
                            host.set_audio_muted(1);
                        }
                    }
                    t.browser = Some(browser);
                    t.asleep = false;
                    t.loading = true;
                }
            });
        }
    }
    let found = with(|s| {
        if index >= s.tabs.len() {
            return None;
        }
        let old = s.tabs.get(s.active).map(|t| t.id);
        let target = s.tabs[index].id;
        if s.other == Some(target) {
            s.other = old.filter(|o| *o != target);
            s.side = !s.side;
        }
        if s.tabs[index].bare() {
            s.other = None;
        }
        s.active = index;
        Some(())
    })
    .flatten();
    if found.is_none() {
        return;
    }
    common(|c| c.stale = true);
    arrange();
    overlay::mask();
    focus_page();
    refresh();
    sync_sheet();
}

pub fn settings_active() -> bool {
    with(|s| s.tabs.get(s.active).is_some_and(|t| t.own() && t.bare())).unwrap_or(false)
}

pub fn retitle_own() {
    let (url, title) = crate::panel::page_meta();
    let changed = with(|s| {
        let t = s.tabs.iter_mut().find(|t| t.own())?;
        if t.url == url {
            return None;
        }
        t.url = url.to_string();
        t.title = title.to_string();
        Some(())
    })
    .flatten()
    .is_some();
    if changed {
        refresh();
    }
}

pub fn sync_sheet() {
    if settings_active() {
        crate::panel::from_url(&address());
        if !crate::panel::settings_open() && !overlay::is_open() {
            overlay::panel_open(crate::panel::Kind::Settings);
        }
    } else if crate::panel::settings_open() {
        overlay::close_quiet();
    }
}

pub fn open_settings() {
    let (url, title) = crate::panel::page_meta();
    match with(|s| s.tabs.iter().position(|t| t.own())).flatten() {
        Some(index) => {
            retitle_own();
            activate(index);
        }
        None => {
            let mut tab = blank(fresh());
            tab.url = url.to_string();
            tab.title = title.to_string();
            let at = insert(tab);
            activate(at);
        }
    }
    if crate::panel::settings_open() && settings_active() {
        crate::panel::draw();
    }
}

pub fn sleep(index: usize) {
    let gone = with(|s| {
        if index == s.active || s.tabs.get(index).is_some_and(|t| s.other == Some(t.id)) {
            return None;
        }
        let t = s.tabs.get_mut(index)?;
        t.watch = None;
        t.asked = None;
        let browser = t.browser.take()?;
        t.asleep = true;
        t.loading = false;
        Some(browser)
    })
    .flatten();
    if let Some(host) = gone.and_then(|b| b.host()) {
        host.close_browser(1);
        refresh();
    }
}

fn idle_limit() -> Duration {
    let debug = if cfg!(debug_assertions) { std::env::var("NISLI_SLEEP_SECS").ok().and_then(|v| v.parse().ok()) } else { None };
    Duration::from_secs(debug.unwrap_or(store::setting("sleep_minutes").and_then(|v| v.as_u64()).unwrap_or(30).max(1) * 60))
}

const PLAYING: &str = "(()=>{try{if(navigator.mediaSession&&navigator.mediaSession.playbackState==='playing')return true;return [...document.querySelectorAll('video,audio')].some(m=>!m.paused&&!m.ended&&m.readyState>2&&!m.muted&&m.volume>0)}catch(e){return false}})()";

fn tick() {
    if !crate::panel::exts_open() {
        let steward = common(|c| {
            c.ward = None;
            c.ready = false;
            c.steward.take()
        });
        if let Some(host) = steward.and_then(|b| b.host()) {
            host.close_browser(1);
        }
    }
    let minutes = store::setting("space_minutes").and_then(|v| v.as_u64()).unwrap_or(30);
    let mut probe = Vec::new();
    if minutes > 0 {
        let gone: Vec<Browser> = with(|s| {
            let now = s.space;
            s.spaces
                .iter_mut()
                .enumerate()
                .filter(|(i, sp)| *i != now && sp.left.elapsed() > Duration::from_secs(minutes * 60))
                .flat_map(|(_, sp)| sp.tabs.iter_mut())
                .filter(|t| !t.pinned && t.browser.is_some() && t.last.elapsed() > Duration::from_secs(minutes * 60))
                .filter_map(|t| {
                    let Some(when) = t.asked else {
                        t.asked = Some(Instant::now());
                        probe.push((t.id, t.browser.as_ref()?.host()?));
                        return None;
                    };
                    if when.elapsed() < Duration::from_secs(40) {
                        return None;
                    }
                    let browser = t.browser.take()?;
                    t.asleep = true;
                    t.loading = false;
                    t.watch = None;
                    t.asked = None;
                    Some(browser)
                })
                .collect()
        })
        .unwrap_or_default();
        for browser in gone {
            if let Some(host) = browser.host() {
                host.close_browser(1);
            }
        }
    }
    let limit = idle_limit();
    let due = with(|s| {
        let active = s.active;
        let other = s.other;
        let mut ask = Vec::new();
        let mut drop = Vec::new();
        for (i, t) in s.tabs.iter_mut().enumerate() {
            if i == active || other == Some(t.id) || t.pinned || t.browser.is_none() || t.last.elapsed() < limit {
                t.asked = None;
                continue;
            }
            match t.asked {
                Some(when) if when.elapsed() > Duration::from_secs(40) => drop.push(i),
                Some(_) => {}
                None => {
                    t.asked = Some(Instant::now());
                    if let Some(host) = t.browser.as_ref().and_then(|b| b.host()) {
                        ask.push((t.id, host));
                    } else {
                        drop.push(i);
                    }
                }
            }
        }
        (ask, drop)
    });
    let Some((ask, drop)) = due else {
        return;
    };
    for (id, host) in ask.into_iter().chain(probe) {
        let mut observer = engine::watch();
        let registration = host.add_dev_tools_message_observer(Some(&mut observer));
        let message = json!({ "id": id, "method": "Runtime.evaluate", "params": { "expression": PLAYING, "returnByValue": true } });
        host.send_dev_tools_message(Some(message.to_string().as_bytes()));
        if let Some(browser) = host.browser() {
            let code = CefString::from(format!("{PLAYING}&&console.log('nisli-playing')").as_str());
            let mut ids = CefStringList::new();
            browser.frame_identifiers(Some(&mut ids));
            let raw: *mut sys::_cef_string_list_t = (&mut ids).into();
            for i in 0..unsafe { sys::cef_string_list_size(raw) } {
                let id = unsafe {
                    let mut value: sys::cef_string_t = std::mem::zeroed();
                    let got = (sys::cef_string_list_value(raw, i, &mut value) > 0).then(|| CefString::from(std::ptr::from_ref(&value)).to_string());
                    sys::cef_string_utf16_clear(&mut value);
                    got
                };
                if let Some(frame) = id.and_then(|f| browser.frame_by_identifier(Some(&CefString::from(f.as_str())))).filter(|f| f.is_main() == 0) {
                    frame.execute_java_script(Some(&code), None, 0);
                }
            }
        }
        with(|s| {
            if let Some(t) = s.tabs.iter_mut().chain(s.spaces.iter_mut().flat_map(|sp| sp.tabs.iter_mut())).find(|t| t.id == id) {
                t.watch = registration;
            }
        });
    }
    for index in drop.into_iter().rev() {
        sleep(index);
    }
    save_session();
}

pub fn answered(id: u32, playing: bool) {
    if !playing {
        return;
    }
    let Some(_scope) = scope_of_tab(id) else {
        return;
    };
    with(|s| {
        let t = s.tabs.iter_mut().chain(s.spaces.iter_mut().flat_map(|sp| sp.tabs.iter_mut())).find(|t| t.id == id)?;
        t.asked.take()?;
        t.last = Instant::now();
        Some(())
    });
}

pub fn playing(bid: i32) {
    let Some(_scope) = scope_of(bid) else {
        parked(bid, |t| {
            if t.asked.take().is_some() {
                t.last = Instant::now();
            }
        });
        return;
    };
    with(|s| {
        let t = s.tabs.iter_mut().find(|t| t.bid() == bid)?;
        t.asked.take()?;
        t.last = Instant::now();
        Some(())
    });
}

fn save_session() {
    if !common(|c| !c.quitting && !c.sealed && std::mem::replace(&mut c.stale, false)) {
        return;
    }
    let pack = |tabs: &[Tab], active: usize, space: &Space| {
        let list: Vec<Value> = tabs
            .iter()
            .filter(|t| t.url.starts_with("http"))
            .map(|t| json!({ "url": t.url, "title": t.title, "pinned": t.pinned, "proxy": t.proxy }))
            .collect();
        let at = tabs.iter().take(active).filter(|t| t.url.starts_with("http")).count();
        json!({ "name": space.name, "icon": space.icon, "tilt": space.tilt, "tabs": list, "active": at })
    };
    let state = SHELLS.with(|s| {
        let list: Vec<Value> = s
            .borrow()
            .iter()
            .filter(|s| !s.closing && !s.private)
            .map(|s| {
                let spaces: Vec<Value> = s
                    .spaces
                    .iter()
                    .enumerate()
                    .map(|(i, sp)| if i == s.space { pack(&s.tabs, s.active, sp) } else { pack(&sp.tabs, sp.active, sp) })
                    .collect();
                let (place, max) = placement(s.hwnd);
                json!({ "spaces": spaces, "space": s.space, "place": place, "max": max })
            })
            .collect();
        json!({ "windows": list })
    });
    store::save_session(&state);
}

#[derive(Default)]
struct Kept {
    name: String,
    icon: Option<String>,
    tilt: Option<f32>,
    tabs: Vec<(String, String, bool, Option<String>)>,
    active: usize,
}

#[derive(Default)]
struct Saved {
    spaces: Vec<Kept>,
    space: usize,
    place: Option<[i32; 4]>,
    max: bool,
}

fn saved() -> Vec<Saved> {
    let mut list = saved_all();
    if store::setting("restore").and_then(|v| v.as_bool()) == Some(false) {
        list.truncate(1);
        for win in &mut list {
            for sp in &mut win.spaces {
                sp.tabs.retain(|t| t.2);
                sp.active = 0;
            }
        }
    }
    list
}

fn saved_all() -> Vec<Saved> {
    let Some(state) = store::load_session() else {
        return Vec::new();
    };
    let kept = |v: &Value| Kept {
        name: v.get("name").and_then(Value::as_str).unwrap_or("Main").to_string(),
        icon: v.get("icon").and_then(Value::as_str).map(str::to_string),
        tilt: v.get("tilt").and_then(Value::as_f64).map(|t| t as f32),
        tabs: v
            .get("tabs")
            .and_then(Value::as_array)
            .map(|tabs| {
                tabs.iter()
                    .filter_map(|t| {
                        Some((
                            t.get("url")?.as_str()?.to_string(),
                            t.get("title").and_then(Value::as_str).unwrap_or("").to_string(),
                            t.get("pinned").and_then(Value::as_bool).unwrap_or(false),
                            t.get("proxy").and_then(Value::as_str).map(str::to_string),
                        ))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        active: v.get("active").and_then(Value::as_u64).unwrap_or(0) as usize,
    };
    let one = |v: &Value| Saved {
        spaces: match v.get("spaces").and_then(Value::as_array) {
            Some(list) if !list.is_empty() => list.iter().map(kept).collect(),
            _ => vec![kept(v)],
        },
        space: v.get("space").and_then(Value::as_u64).unwrap_or(0) as usize,
        place: v.get("place").and_then(Value::as_array).and_then(|p| {
            let n: Vec<i32> = p.iter().filter_map(|n| n.as_i64().map(|n| n as i32)).collect();
            (n.len() == 4).then(|| [n[0], n[1], n[2], n[3]])
        }),
        max: v.get("max").and_then(Value::as_bool).unwrap_or(false),
    };
    match state.get("windows").and_then(Value::as_array) {
        Some(list) => list.iter().map(one).collect(),
        None => vec![one(&state)],
    }
}

pub fn start() -> bool {
    let forced: Vec<i32> = std::env::var("NISLI_WINDOW")
        .map(|v| v.split(',').filter_map(|n| n.trim().parse().ok()).collect())
        .unwrap_or_default();
    let forced = (forced.len() == 4).then(|| [forced[0], forced[1], forced[2], forced[3]]);
    common(|c| c.quiet = forced.is_some());
    let mut list = saved();
    if list.is_empty() {
        list.push(Saved { spaces: vec![Kept { name: "Main".to_string(), ..Default::default() }], ..Default::default() });
    }
    let mut restored = false;
    let mut first: HWND = std::ptr::null_mut();
    let mut made = 0;
    for (i, win) in list.into_iter().enumerate() {
        if i > 0 && win.spaces.iter().all(|sp| sp.tabs.is_empty()) {
            continue;
        }
        let place = match forced {
            Some(at) => Some([at[0] + 40 * made, at[1] + 40 * made, at[2], at[3]]),
            None => win.place.filter(on_screen),
        };
        let hwnd = make(place, false);
        made += 1;
        if first.is_null() {
            first = hwnd;
        }
        {
            let _scope = enter(hwnd);
            let now = win.space.min(win.spaces.len().saturating_sub(1));
            let mut spaces = Vec::new();
            let mut live = (Vec::new(), 0);
            for (n, kept) in win.spaces.into_iter().enumerate() {
                let tabs: Vec<Tab> = kept
                    .tabs
                    .into_iter()
                    .map(|(url, title, pinned, proxy)| {
                        let mut tab = blank(fresh());
                        let cached = store::host_key(&store::host(&url));
                        tab.icon = if store::load_icon(cached) { cached } else { 0 };
                        tab.url = url;
                        tab.title = title;
                        tab.pinned = pinned;
                        tab.proxy = proxy;
                        tab.asleep = true;
                        tab
                    })
                    .collect();
                let active = kept.active.min(tabs.len().saturating_sub(1));
                let icon = kept.icon.unwrap_or_else(|| if n == 0 { "house".to_string() } else { crate::lucide::SPACES[(n * 5 + 4) % crate::lucide::SPACES.len()].to_string() });
                if n == now {
                    live = (tabs, active);
                    spaces.push(Space { name: kept.name, icon, tilt: kept.tilt.unwrap_or(TILTS[n % TILTS.len()]), tabs: Vec::new(), active: 0, left: Instant::now() });
                } else {
                    spaces.push(Space { name: kept.name, icon, tilt: kept.tilt.unwrap_or(TILTS[n % TILTS.len()]), tabs, active, left: Instant::now() });
                }
            }
            let count = live.0.len();
            with(|s| {
                s.spaces = spaces;
                s.space = now;
                s.tabs = live.0;
            });
            if i == 0 {
                paint::tilt(with(|s| s.spaces.get(s.space).map(|sp| sp.tilt)).flatten().unwrap_or(0.0));
            }
            if count > 0 {
                activate(live.1);
                restored |= i == 0;
            } else if i > 0 {
                new_tab();
            }
        }
        let max = win.max && forced.is_none();
        if max {
            fill_monitor(hwnd);
        }
        with(|s| s.showing = Some(max));
        unsafe { SetTimer(hwnd, 13, 4000, None) };
        queue_preload(hwnd);
    }
    FRONT.with(|f| f.set(first));
    let quiet = forced.is_some() && std::env::var_os("NISLI_INTRO").is_none();
    if !first.is_null() && !quiet && store::setting("intro").and_then(|v| v.as_bool()).unwrap_or(true) {
        for hwnd in windows() {
            let _scope = enter(hwnd);
            overlay::intro();
        }
    } else {
        intro_done();
    }
    restored
}

pub fn reveal_pending(hwnd: HWND) {
    let _scope = enter(hwnd);
    show_now(hwnd);
}

fn splash(hwnd: HWND) {
    let started = paint::edit(|p| {
        if !p.intro_armed || p.intro.is_some() {
            return false;
        }
        p.intro = Some(Instant::now());
        p.intro_clock = 0.0;
        p.intro_last = None;
        p.skip = 0.0;
        true
    })
    .unwrap_or(false);
    if started {
        overlay::splash();
        unsafe { SetTimer(hwnd, 13, ((paint::INTRO + 0.6) * 1000.0) as u32, None) };
    }
    if with(|s| s.showing.is_none()).unwrap_or(true) {
        overlay::place();
    }
    let _ = hwnd;
}

fn show_now(hwnd: HWND) {
    let Some(max) = with(|s| s.showing.take()).flatten() else {
        return;
    };
    unsafe { KillTimer(hwnd, 13) };
    reveal(hwnd, max);
    if let Some(normal) = NORMAL.with(|n| n.borrow_mut().remove(&(hwnd as isize))) {
        let mut place: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
        place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        unsafe {
            GetWindowPlacement(hwnd, &mut place);
            place.rcNormalPosition = normal;
            place.showCmd = SW_SHOWMAXIMIZED as u32;
            SetWindowPlacement(hwnd, &place);
        }
    }
    overlay::place();
}

fn fill_monitor(hwnd: HWND) {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONEAREST, MonitorFromWindow};
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    unsafe {
        if GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) != 0 {
            let r = info.rcWork;
            let mut place: WINDOWPLACEMENT = std::mem::zeroed();
            place.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
            GetWindowPlacement(hwnd, &mut place);
            NORMAL.with(|n| n.borrow_mut().insert(hwnd as isize, place.rcNormalPosition));
            SetWindowPos(hwnd, std::ptr::null_mut(), r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}

fn queue_preload(hwnd: HWND) {
    let most = store::setting("preload").and_then(|v| v.as_u64()).unwrap_or(4) as usize;
    let _scope = enter(hwnd);
    let picks = with(|s| {
        let active = s.active as i64;
        let mut list: Vec<(i64, u32)> = s
            .tabs
            .iter()
            .enumerate()
            .filter(|(i, t)| *i as i64 != active && t.asleep && !t.own() && !t.url.is_empty())
            .map(|(i, t)| (if t.pinned { -1 } else { (i as i64 - active).abs() }, t.id))
            .collect();
        list.sort();
        let pinned = list.iter().filter(|e| e.0 < 0).count();
        list.into_iter().take(pinned + most).map(|e| e.1).collect::<Vec<_>>()
    })
    .unwrap_or_default();
    PRELOAD.with(|p| p.borrow_mut().extend(picks.into_iter().map(|id| (hwnd as isize, id))));
}

pub fn intro_done() {
    for hwnd in windows() {
        unsafe { SetTimer(hwnd, 12, 140, None) };
    }
    if let Some(url) = crate::news::pending() {
        if let Some(hwnd) = windows().first().copied() {
            let _scope = enter(hwnd);
            open(&url);
        }
    }
}

fn preload_next(hwnd: HWND) {
    let next = PRELOAD.with(|p| {
        let mut p = p.borrow_mut();
        let at = p.iter().position(|e| e.0 == hwnd as isize)?;
        Some(p.remove(at).1)
    });
    let Some(id) = next else {
        return;
    };
    let target = with(|s| s.tabs.iter().position(|t| t.id == id && t.asleep).map(|i| (i, s.tabs[i].url.clone()))).flatten();
    if let Some((index, url)) = target {
        if let Some(browser) = revive(&url, index) {
            let child = handle(&browser);
            if !child.is_null() {
                unsafe { ShowWindow(child, SW_HIDE) };
            }
            with(|s| {
                if let Some(t) = s.tabs.get_mut(index) {
                    if t.muted {
                        if let Some(host) = browser.host() {
                            host.set_audio_muted(1);
                        }
                    }
                    t.browser = Some(browser);
                    t.asleep = false;
                    t.loading = true;
                    t.last = Instant::now();
                }
            });
            arrange();
            refresh();
        }
    }
    if PRELOAD.with(|p| p.borrow().iter().any(|e| e.0 == hwnd as isize)) {
        unsafe { SetTimer(hwnd, 12, 160, None) };
    }
}

pub fn step(by: i32) {
    let next = with(|s| {
        let n = s.tabs.len() as i32;
        if n == 0 { 0 } else { (s.active as i32 + by).rem_euclid(n) as usize }
    });
    if let Some(next) = next {
        activate(next);
    }
}

pub fn close(index: usize) {
    match with(|s| s.tabs.get(index).map(|t| t.browser.clone())).flatten() {
        Some(Some(browser)) => {
            if let Some(host) = browser.host() {
                host.close_browser(0);
            }
        }
        Some(None) => dropped(index),
        None => {}
    }
}

pub fn close_others(index: usize) {
    let ids = with(|s| s.tabs.iter().enumerate().filter(|(i, t)| *i != index && !t.pinned).map(|(_, t)| t.id).collect::<Vec<_>>());
    close_ids(ids.unwrap_or_default());
}

pub fn close_right(index: usize) {
    let ids = with(|s| s.tabs.iter().enumerate().filter(|(i, t)| *i > index && !t.pinned).map(|(_, t)| t.id).collect::<Vec<_>>());
    close_ids(ids.unwrap_or_default());
}

fn close_ids(ids: Vec<u32>) {
    for id in ids {
        if let Some(index) = with(|s| s.tabs.iter().position(|t| t.id == id)).flatten() {
            close(index);
        }
    }
}

pub fn reopen() {
    match common(|c| c.closed.pop()) {
        Some(url) => open(&url),
        None => overlay::toast("No closed tabs to reopen"),
    }
}

pub fn say(text: &str) {
    let front = FRONT.with(|f| f.get());
    if !front.is_null() {
        let _scope = enter(front);
        overlay::toast(text);
    }
}

pub fn duplicate(index: usize) {
    if let Some(url) = with(|s| s.tabs.get(index).map(|t| t.url.clone())).flatten() {
        if url.is_empty() { new_tab() } else { open(&url) }
    }
}

fn keep_active(s: &mut Shell, id: u32) {
    if let Some(at) = s.tabs.iter().position(|t| t.id == id) {
        s.active = at;
    }
}

pub fn pin(index: usize) {
    with(|s| {
        if index >= s.tabs.len() {
            return;
        }
        let current = s.tabs[s.active].id;
        let mut tab = s.tabs.remove(index);
        tab.pinned = !tab.pinned;
        let edge = s.tabs.iter().filter(|t| t.pinned).count();
        s.tabs.insert(edge, tab);
        keep_active(s, current);
    });
    common(|c| c.stale = true);
    refresh();
}

pub fn mute(index: usize) {
    with(|s| {
        if let Some(t) = s.tabs.get_mut(index) {
            t.muted = !t.muted;
            if let Some(host) = t.browser.as_ref().and_then(|b| b.host()) {
                host.set_audio_muted(t.muted as i32);
            }
        }
    });
    refresh();
}

pub fn shift(from: usize, to: usize) {
    with(|s| {
        if from >= s.tabs.len() || to >= s.tabs.len() || from == to || s.tabs[from].pinned != s.tabs[to].pinned {
            return;
        }
        let current = s.tabs[s.active].id;
        let tab = s.tabs.remove(from);
        s.tabs.insert(to, tab);
        keep_active(s, current);
    });
    common(|c| c.stale = true);
    strip::refresh();
}

pub fn frame(action: i32) {
    let hwnd = window();
    unsafe {
        match action {
            0 => {
                ShowWindow(hwnd, SW_MINIMIZE);
            }
            1 => {
                ShowWindow(hwnd, if IsZoomed(hwnd) != 0 { SW_RESTORE } else { SW_MAXIMIZE });
            }
            _ => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
        }
    }
}

pub fn travel(by: i32) {
    if let Some(browser) = current() {
        if by < 0 { browser.go_back() } else { browser.go_forward() }
    }
}

pub fn reload(index: Option<usize>) {
    let browser = match index {
        Some(i) => with(|s| s.tabs.get(i).and_then(|t| t.browser.clone())).flatten(),
        None => current(),
    };
    if let Some(browser) = browser {
        if browser.is_loading() != 0 { browser.stop_load() } else { browser.reload() }
    }
}

pub fn reload_now(index: Option<usize>) {
    if let Some(browser) = with(|s| s.tabs.get(index.unwrap_or(s.active)).and_then(|t| t.browser.clone())).flatten() {
        browser.reload();
    }
}

pub fn bookmark() {
    if let Some((title, url)) = with(|s| s.tabs.get(s.active).map(|t| (t.title.clone(), t.url.clone()))).flatten() {
        let added = store::toggle_mark(&title, &url);
        fetch_icons();
        refresh_all();
        if added == Some(true) {
            overlay::toast("Saved to bookmarks");
        } else if added == Some(false) {
            overlay::toast("Removed from bookmarks");
        }
    }
}

fn tab_mut<R>(bid: i32, f: impl FnOnce(&mut Tab) -> R) -> Option<R> {
    with(|s| s.tabs.iter_mut().find(|t| t.bid() == bid).map(f)).flatten()
}

fn parked<R>(bid: i32, f: impl FnOnce(&mut Tab) -> R) -> Option<R> {
    SHELLS.with(|s| s.borrow_mut().iter_mut().flat_map(|s| s.spaces.iter_mut()).flat_map(|sp| sp.tabs.iter_mut()).find(|t| t.bid() == bid).map(f))
}

const TILTS: [f32; 8] = [0.0, -44.0, 56.0, 24.0, -80.0, 100.0, -20.0, 140.0];

pub fn switch_space(index: usize) {
    let fog = store::setting("ws_fog").and_then(|v| v.as_bool()).unwrap_or(true);
    let ok = with(|s| index < s.spaces.len() && index != s.space).unwrap_or(false);
    let me = window();
    if !fog || !ok || me.is_null() || unsafe { IsWindowVisible(me) } == 0 || unsafe { IsIconic(me) } != 0 {
        PENDING.set((0, usize::MAX));
        return swap_space(index, fog && ok);
    }
    let (name, icon) = with(|s| (s.spaces[index].name.clone(), s.spaces[index].icon.clone())).unwrap_or_default();
    let waiting = PENDING.get().0 == me as isize;
    PENDING.set((me as isize, index));
    overlay::veil(&name, &icon);
    if !waiting {
        unsafe { SetTimer(overlay(), 24, 200, None) };
    }
}

pub fn switch_pending() {
    let (hwnd, index) = PENDING.replace((0, usize::MAX));
    if hwnd != 0 && hwnd == window() as isize && index != usize::MAX {
        swap_space(index, false);
    }
}

fn swap_space(index: usize, fog: bool) {
    let moved = with(|s| {
        if index >= s.spaces.len() || index == s.space {
            return None;
        }
        let hide: Vec<HWND> = s.tabs.iter().filter_map(|t| t.browser.as_ref().map(handle)).collect();
        let from = s.space;
        s.other = None;
        s.spaces[from].tabs = std::mem::take(&mut s.tabs);
        s.spaces[from].active = s.active;
        s.spaces[from].left = Instant::now();
        s.tabs = std::mem::take(&mut s.spaces[index].tabs);
        s.active = s.spaces[index].active.min(s.tabs.len().saturating_sub(1));
        s.space = index;
        Some((hide, s.tabs.is_empty(), s.active, s.spaces[index].name.clone(), s.spaces[index].icon.clone(), s.spaces[index].tilt))
    })
    .flatten();
    let Some((hide, empty, active, name, icon, tilt)) = moved else {
        return;
    };
    if fog {
        overlay::veil(&name, &icon);
    }
    for child in hide {
        if !child.is_null() {
            unsafe { ShowWindow(child, SW_HIDE) };
        }
    }
    common(|c| c.stale = true);
    paint::tilt(tilt);
    if empty {
        new_tab();
    } else {
        activate(active);
    }
    overlay::mask();
}

pub fn new_space(name: &str, icon: &str, tilt: Option<f32>) {
    if with(|s| s.private) == Some(true) {
        return overlay::toast("A private window has no workspaces");
    }
    let index = with(|s| {
        let tilt = tilt.unwrap_or(TILTS[s.spaces.len() % TILTS.len()]);
        let name: String = name.trim().chars().take(18).collect();
        s.spaces.push(Space { name: if name.is_empty() { "Workspace".to_string() } else { name }, icon: icon.to_string(), tilt, tabs: Vec::new(), active: 0, left: Instant::now() });
        s.spaces.len() - 1
    });
    if let Some(index) = index {
        switch_space(index);
    }
}

pub fn drop_space(index: usize) {
    let (count, now) = with(|s| (s.spaces.len(), s.space)).unwrap_or((0, 0));
    if count < 2 || index >= count {
        return;
    }
    if index == now {
        PENDING.set((0, usize::MAX));
        swap_space(if index == 0 { 1 } else { index - 1 }, false);
    }
    let gone = with(|s| {
        let space = s.spaces.remove(index);
        if s.space > index {
            s.space -= 1;
        }
        space.tabs
    })
    .unwrap_or_default();
    for tab in gone {
        if let Some(host) = tab.browser.as_ref().and_then(|b| b.host()) {
            host.close_browser(1);
        }
    }
    common(|c| c.stale = true);
    paint::tilt(with(|s| s.spaces.get(s.space).map(|sp| sp.tilt)).flatten().unwrap_or(0.0));
    refresh();
}

pub fn space_info(index: usize) -> Option<(String, String, f32)> {
    with(|s| s.spaces.get(index).map(|sp| (sp.name.clone(), sp.icon.clone(), sp.tilt))).flatten()
}

pub fn space_briefs() -> Vec<(String, String, f32, usize, usize, bool)> {
    with(|s| {
        s.spaces
            .iter()
            .enumerate()
            .map(|(i, sp)| {
                let tabs = if i == s.space { &s.tabs } else { &sp.tabs };
                (sp.name.clone(), sp.icon.clone(), sp.tilt, tabs.len(), tabs.iter().filter(|t| t.asleep).count(), i == s.space)
            })
            .collect()
    })
    .unwrap_or_default()
}

pub fn edit_space(index: usize, name: &str, icon: &str, tilt: f32) {
    let now = with(|s| {
        let live = s.space == index;
        if let Some(sp) = s.spaces.get_mut(index) {
            let name: String = name.trim().chars().take(18).collect();
            if !name.is_empty() {
                sp.name = name;
            }
            sp.icon = icon.to_string();
            sp.tilt = tilt;
        }
        live
    });
    if now == Some(true) {
        paint::tilt(tilt);
    }
    common(|c| c.stale = true);
    refresh();
}

pub fn move_space(index: usize, by: i32) {
    with(|s| {
        let to = index as i32 + by;
        if to < 0 || to as usize >= s.spaces.len() || index >= s.spaces.len() {
            return;
        }
        let to = to as usize;
        s.spaces.swap(index, to);
        if s.space == index {
            s.space = to;
        } else if s.space == to {
            s.space = index;
        }
    });
    common(|c| c.stale = true);
    refresh();
}

pub fn sleep_space(index: usize) {
    let live = with(|s| s.space == index).unwrap_or(false);
    if live {
        return sleep_others();
    }
    let gone: Vec<Browser> = with(|s| {
        let mut out = Vec::new();
        if let Some(sp) = s.spaces.get_mut(index) {
            for tab in sp.tabs.iter_mut().filter(|t| !t.pinned) {
                if let Some(browser) = tab.browser.take() {
                    tab.asleep = true;
                    out.push(browser);
                }
            }
        }
        out
    })
    .unwrap_or_default();
    for browser in gone {
        if let Some(host) = browser.host() {
            host.close_browser(1);
        }
    }
    refresh();
}

pub fn move_tab(index: usize, to: usize) {
    let ok = with(|s| to != s.space && to < s.spaces.len() && index < s.tabs.len()).unwrap_or(false);
    if !ok {
        return;
    }
    if with(|s| s.tabs.len()).unwrap_or(0) < 2 {
        new_tab();
    }
    let Some(mut tab) = lift(index) else {
        return;
    };
    tab.pinned = false;
    let title = if tab.title.is_empty() { tab.url.clone() } else { tab.title.clone() };
    let name = with(|s| {
        let name = s.spaces[to].name.clone();
        s.spaces[to].tabs.push(tab);
        name
    })
    .unwrap_or_default();
    common(|c| c.stale = true);
    refresh();
    overlay::toast(&format!("{title} moved to {name}"));
}

pub fn space_count() -> usize {
    with(|s| s.spaces.len()).unwrap_or(1)
}

pub fn titled(bid: i32, title: String) {
    let Some(_scope) = scope_of(bid) else {
        parked(bid, |t| t.title = title);
        return;
    };
    common(|c| c.stale = true);
    let seen = tab_mut(bid, |t| {
        t.title = title.clone();
        t.url.clone()
    });
    if let Some(url) = seen.filter(|_| with(|s| s.private) != Some(true)) {
        store::visit(&url, &title);
    }
    refresh();
}

pub fn moved(bid: i32, url: String) {
    if adopt(bid, &url) {
        return;
    }
    let Some(_scope) = scope_of(bid) else {
        parked(bid, |t| {
            t.url = url;
            common(|c| c.stale = true);
        });
        return;
    };
    common(|c| c.stale = true);
    tab_mut(bid, |t| {
        if store::host(&t.url) != store::host(&url) || t.icon == 0 {
            let cached = store::host_key(&store::host(&url));
            t.icon = if store::load_icon(cached) { cached } else { 0 };
            t.icon_url.clear();
        }
        t.url = url;
    });
    refresh();
}

pub fn loading(bid: i32, loading: bool, back: bool, forward: bool) {
    if !loading && common(|c| !c.fetched && c.helper.as_ref().is_some_and(|b| b.identifier() == bid)) {
        return issue();
    }
    if common(|c| c.steward.as_ref().is_some_and(|b| b.identifier() == bid)) {
        if !loading {
            common(|c| c.ready = true);
            exts_ask();
        }
        return;
    }
    let Some(_scope) = scope_of(bid) else {
        parked(bid, |t| {
            t.loading = loading;
            t.back = back;
            t.forward = forward;
        });
        return;
    };
    let page = tab_mut(bid, |t| {
        t.loading = loading;
        t.back = back;
        t.forward = forward;
        (!loading && t.url.starts_with("http")).then(|| (t.browser.clone(), t.url.clone(), t.title.clone())).and_then(|(b, u, n)| b.map(|b| (b, u, n)))
    })
    .flatten();
    if let Some((browser, url, title)) = page.as_ref().filter(|_| with(|s| s.private) == Some(false)) {
        if let Some(host) = browser.host() {
            crate::rewind::capture(&host, url, title);
        }
    }
    let page = page.map(|(b, _, _)| b);
    if let Some(browser) = page.filter(|_| with(|s| s.private) == Some(false)) {
        crate::vault::arm(&browser);
    }
    refresh();
}

pub fn screenshot() {
    let page = with(|s| s.tabs.get(s.active).filter(|t| t.url.starts_with("http")).and_then(|t| t.browser.as_ref().and_then(|b| b.host()).map(|h| (h, t.url.clone())))).flatten();
    match page {
        Some((host, url)) => crate::shot::take(&host, &url),
        None => overlay::toast("Open a web page first"),
    }
}

pub fn saving(bid: i32, has_page: bool) {
    let Some(_scope) = scope_of(bid) else {
        return;
    };
    let index = with(|s| s.tabs.iter().position(|t| t.bid() == bid && t.title.is_empty())).flatten();
    if let Some(index) = index.filter(|_| !has_page) {
        close(index);
    }
}

pub fn park(bid: i32, has_page: bool) -> Option<Browser> {
    if has_page {
        return None;
    }
    let _scope = scope_of(bid)?;
    let index = with(|s| s.tabs.iter().position(|t| t.bid() == bid && t.title.is_empty())).flatten()?;
    let browser = with(|s| s.tabs.get_mut(index).and_then(|t| t.browser.take())).flatten()?;
    let child = handle(&browser);
    if !child.is_null() {
        unsafe { ShowWindow(child, SW_HIDE) };
    }
    dropped(index);
    Some(browser)
}

pub fn favicon(bid: i32, url: String) {
    let pick = |t: &mut Tab| {
        if t.icon_url == url {
            return None;
        }
        t.icon_url = url.clone();
        Some((t.browser.clone(), store::host_key(&store::host(&t.url))))
    };
    let found = match scope_of(bid) {
        Some(_scope) => tab_mut(bid, pick),
        None => parked(bid, pick),
    }
    .flatten();
    if let Some((Some(browser), alias)) = found {
        if let Some(host) = browser.host() {
            let mut done = engine::icon_done(bid, store::key(&url), alias);
            host.download_image(Some(&CefString::from(url.as_str())), 1, 64, 0, Some(&mut done));
        }
    }
}

pub fn iconed(bid: i32, key: u64) {
    let Some(_scope) = scope_of(bid) else {
        parked(bid, |t| t.icon = key);
        return;
    };
    tab_mut(bid, |t| t.icon = key);
    refresh();
}

pub fn fetched_one() {
    let done = common(|c| {
        c.owed = c.owed.saturating_sub(1);
        if c.owed == 0 { c.helper.take() } else { None }
    });
    if let Some(host) = done.and_then(|b| b.host()) {
        host.close_browser(1);
    }
}

const PATHS: [&str; 4] = ["favicon.ico", "favicon.png", "apple-touch-icon.png", "favicon.svg"];
pub const ENGINE_HOSTS: [&str; 4] = ["google.com", "duckduckgo.com", "bing.com", "brave.com"];

fn wanted() -> Vec<String> {
    fn hosts(marks: &[store::Mark], out: &mut Vec<String>) {
        for mark in marks {
            if mark.url.is_empty() {
                hosts(&mark.kids, out);
            } else {
                out.push(store::host(&mark.url));
            }
        }
    }
    let mut list = Vec::new();
    hosts(&store::marks(), &mut list);
    list.extend(ENGINE_HOSTS.iter().map(|h| h.to_string()));
    list.extend(shortcuts().iter().map(|s| store::host(&s.2)));
    list.sort();
    list.dedup();
    list.retain(|name| !name.is_empty() && !store::load_icon(store::host_key(name)));
    list
}

fn ask(host: &BrowserHost, name: &str, step: usize) {
    let mut done = engine::mark_done(name.to_string(), step, store::host_key(name));
    let url = format!("https://{name}/{}", PATHS[step]);
    host.download_image(Some(&CefString::from(url.as_str())), 1, 64, 0, Some(&mut done));
}

fn issue() {
    common(|c| c.fetched = true);
    let Some(host) = common(|c| c.helper.as_ref().and_then(|b| b.host())) else {
        return;
    };
    for name in wanted() {
        common(|c| c.owed += 1);
        ask(&host, &name, 0);
    }
    if common(|c| c.owed) == 0 {
        common(|c| c.owed = 1);
        fetched_one();
    }
}

pub fn icon_missed(name: &str, step: usize) {
    match common(|c| c.helper.as_ref().and_then(|b| b.host())) {
        Some(host) if step + 1 < PATHS.len() => ask(&host, name, step + 1),
        _ => fetched_one(),
    }
}

const ASK: u32 = 880_001;
const SET: u32 = 880_002;

pub fn exts_sync() {
    match common(|c| (c.steward.is_some(), c.ready)) {
        (false, _) => {
            let Some(steward) = spawn_in("chrome://extensions/", None) else {
                return;
            };
            unsafe { ShowWindow(handle(&steward), SW_HIDE) };
            let mut observer = engine::ward();
            let registration = steward.host().and_then(|host| host.add_dev_tools_message_observer(Some(&mut observer)));
            common(|c| {
                c.steward = Some(steward);
                c.ward = registration;
                c.ready = false;
            });
        }
        (true, true) => exts_ask(),
        _ => {}
    }
}

fn exts_run(id: u32, code: &str) {
    let Some(host) = common(|c| c.steward.as_ref().and_then(|b| b.host())) else {
        return;
    };
    let message = json!({ "id": id, "method": "Runtime.evaluate", "params": { "expression": code, "awaitPromise": true, "returnByValue": true, "userGesture": true } });
    host.send_dev_tools_message(Some(message.to_string().as_bytes()));
}

fn exts_ask() {
    exts_run(ASK, "new Promise(r=>chrome.developerPrivate.getExtensionsInfo({includeDisabled:true,includeTerminated:true},l=>r(JSON.stringify(l.filter(e=>e.type==='EXTENSION').map(e=>[e.id,e.name,e.state==='ENABLED'])))))");
}

pub fn exts_set(id: &str, on: bool) {
    if !id.chars().all(|c| c.is_ascii_lowercase()) {
        return;
    }
    exts_run(SET, &format!("new Promise(r=>chrome.management.setEnabled('{id}',{on},()=>r(1)))"));
}

pub fn warded(id: u32, ok: bool, text: &str) {
    if id == SET {
        return exts_ask();
    }
    if id != ASK || !ok {
        return;
    }
    let rows = serde_json::from_str::<Value>(text)
        .ok()
        .and_then(|v| v.get("result")?.get("value")?.as_str().map(str::to_string))
        .and_then(|inner| serde_json::from_str::<Value>(&inner).ok())
        .and_then(|v| v.as_array().cloned());
    let Some(rows) = rows else {
        return;
    };
    let list = rows
        .iter()
        .filter_map(|r| Some((r.get(0)?.as_str()?.to_string(), r.get(1)?.as_str()?.to_string(), r.get(2)?.as_bool()?)))
        .collect();
    crate::exts::learn(list);
    overlay::tick();
}

pub fn fetch_icons() {
    if common(|c| c.fetched || c.helper.is_some()) {
        return;
    }
    if wanted().is_empty() {
        common(|c| c.fetched = true);
        return;
    }
    let Some(helper) = spawn("about:blank") else {
        return;
    };
    unsafe { ShowWindow(handle(&helper), SW_HIDE) };
    common(|c| c.helper = Some(helper));
}

fn refresh() {
    let state = with(|s| {
        s.tabs.get(s.active).map(|t| {
            let name = if t.home() {
                "New tab".to_string()
            } else if t.title.is_empty() {
                t.url.clone()
            } else {
                t.title.clone()
            };
            (s.hwnd, format!("{name} - Nisli"))
        })
    })
    .flatten();
    if let Some((hwnd, title)) = state {
        unsafe { SetWindowTextW(hwnd, wide(&title).as_ptr()) };
        crate::devtools::sync(hwnd);
    }
    strip::refresh();
}

pub const PREFIXES: [(&str, &str, &str); 5] = [
    ("yt", "YouTube", "https://www.youtube.com/results?search_query="),
    ("gh", "GitHub", "https://github.com/search?q="),
    ("w", "Wikipedia", "https://en.wikipedia.org/w/index.php?search="),
    ("r", "Reddit", "https://www.reddit.com/search/?q="),
    ("maps", "Maps", "https://maps.google.com/?q="),
];

fn escape(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn engine() -> String {
    store::setting("search").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_default()
}

pub fn shortcuts() -> Vec<(String, String, String)> {
    match store::setting("shortcuts").and_then(|v| v.as_array().cloned()) {
        Some(list) => list
            .iter()
            .filter_map(|row| {
                let row = row.as_array()?;
                Some((row.first()?.as_str()?.to_string(), row.get(1)?.as_str()?.to_string(), row.get(2)?.as_str()?.to_string()))
            })
            .collect(),
        None => PREFIXES.iter().map(|p| (p.0.to_string(), p.1.to_string(), p.2.to_string())).collect(),
    }
}

pub fn set_shortcuts(list: &[(String, String, String)]) {
    store::set_setting("shortcuts", Value::Array(list.iter().map(|r| json!([r.0, r.1, r.2])).collect()));
}

pub fn reset_shortcuts() {
    store::set_setting("shortcuts", Value::Null);
}

fn shortcut_site(text: &str) -> Option<(String, String)> {
    let word = text.trim();
    if word.is_empty() || word.contains(' ') {
        return None;
    }
    let found = shortcuts().into_iter().find(|p| p.0 == word)?;
    let from = found.2.find("://").map(|i| i + 3)?;
    let end = found.2[from..].find('/').map(|i| from + i).unwrap_or(found.2.len());
    Some((found.1, format!("{}/", &found.2[..end])))
}

fn shortcut(text: &str) -> Option<(String, String)> {
    let (word, rest) = text.trim().split_once(' ')?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let found = shortcuts().into_iter().find(|p| p.0 == word)?;
    let url = if found.2.contains("%s") { found.2.replace("%s", &escape(rest)) } else { format!("{}{}", found.2, escape(rest)) };
    Some((found.1, url))
}

pub fn notify_rule(host: &str) -> Option<bool> {
    if store::setting("notify").and_then(|v| v.as_bool()) == Some(false) {
        return Some(false);
    }
    store::setting("notify_sites").and_then(|v| v.get(host).and_then(Value::as_bool))
}

pub fn notify_set(host: &str, on: bool) {
    let mut map = store::setting("notify_sites").filter(Value::is_object).unwrap_or_else(|| json!({}));
    map[host] = json!(on);
    store::set_setting("notify_sites", map);
}

pub fn notify_sites() -> Vec<String> {
    let mut list: Vec<String> = store::setting("notify_sites")
        .and_then(|v| v.as_object().map(|m| m.iter().filter(|(_, on)| on.as_bool() == Some(true)).map(|(host, _)| host.clone()).collect()))
        .unwrap_or_default();
    list.sort();
    list
}

pub fn notify_answered(origin: &str) {
    let mut list = notify_origins();
    if !list.iter().any(|o| o == origin) {
        list.push(origin.to_string());
        store::set_setting("notify_origins", json!(list));
    }
}

pub fn notify_sync(host: Option<&str>, forget: bool) {
    let Some(ctx) = request_context_get_global_context() else {
        return;
    };
    let on = |origin: &str| !forget && notify_rule(&store::host(origin)) == Some(true);
    let sites: Vec<String> = store::setting("notify_sites").and_then(|v| v.as_object().map(|m| m.keys().cloned().collect())).unwrap_or_default();
    let guessed = sites.iter().flat_map(|h| [format!("https://{h}/"), format!("https://www.{h}/")]).filter(|o| !on(o));
    for origin in notify_origins().into_iter().chain(guessed).filter(|o| host.is_none_or(|h| store::host(o) == h)) {
        let value = if on(&origin) { ContentSettingValues::ALLOW } else { ContentSettingValues::DEFAULT };
        ctx.set_content_setting(Some(&CefString::from(origin.as_str())), None, ContentSettingTypes::NOTIFICATIONS, value);
    }
    if forget {
        store::set_setting("notify_origins", json!([]));
    }
}

fn notify_origins() -> Vec<String> {
    store::setting("notify_origins").and_then(|v| v.as_array().map(|list| list.iter().filter_map(|o| o.as_str().map(str::to_string)).collect())).unwrap_or_default()
}

pub fn open_asleep(url: &str, title: &str) {
    let mut tab = blank(fresh());
    tab.url = url.to_string();
    tab.title = title.to_string();
    tab.asleep = true;
    with(|s| s.tabs.push(tab));
    refresh();
}

pub fn refetch_icons() {
    common(|c| c.fetched = false);
    fetch_icons();
}

pub fn search_note(text: &str) -> String {
    if let Some((name, _)) = shortcut(text) {
        return format!("Search {name}");
    }
    if let Some((name, _)) = shortcut_site(text) {
        return format!("Open {name}");
    }
    format!(
        "Search {}",
        match engine().as_str() {
            "duckduckgo" => "DuckDuckGo",
            "bing" => "Bing",
            "brave" => "Brave",
            _ => "Google",
        }
    )
}

pub fn local(text: &str) -> bool {
    let head = text.split(['/', '?', '#']).next().unwrap_or("");
    let host = head.rsplit_once(':').filter(|(_, port)| port.bytes().all(|b| b.is_ascii_digit())).map_or(head, |(host, _)| host);
    let host = host.trim_matches(['[', ']']).to_ascii_lowercase();
    !text.contains(' ') && (host == "localhost" || host.ends_with(".localhost") || host.parse::<std::net::IpAddr>().is_ok())
}

pub fn submit(text: &str) {
    let text = text.trim();
    if text.is_empty() {
        return;
    }
    let url = if text.contains("://") || text.starts_with("chrome:") || text.starts_with("about:") {
        text.to_string()
    } else if local(text) {
        format!("http://{text}")
    } else if text.contains('.') && !text.contains(' ') {
        format!("https://{text}")
    } else {
        match shortcut(text).or_else(|| shortcut_site(text)).map(|found| found.1) {
            Some(url) => url,
            None => {
                let query = escape(text);
                match engine().as_str() {
                    "duckduckgo" => format!("https://duckduckgo.com/?q={query}"),
                    "bing" => format!("https://www.bing.com/search?q={query}"),
                    "brave" => format!("https://search.brave.com/search?q={query}"),
                    _ => format!("https://www.google.com/search?q={query}"),
                }
            }
        }
    };
    navigate(&url);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let _scope = enter(hwnd);
    match msg {
        WM_SIZE => {
            paint::edit(|p| p.paused = wparam == 1);
            if wparam != 1 {
                let bar = with(|s| s.strip);
                if let Some(bar) = bar {
                    let (w, h) = client(hwnd);
                    unsafe { SetWindowPos(bar, HWND_BOTTOM, 0, 0, w, h, SWP_NOACTIVATE | SWP_NOREDRAW) };
                }
                if !with(|s| std::mem::replace(&mut s.sizing, true)).unwrap_or(true) {
                    unsafe { PostMessageW(hwnd, RELAYOUT, 0, 0) };
                }
            }
            common(|c| c.stale = true);
            0
        }
        paint::PAINTED => {
            let intro = paint::edit(|p| p.intro_armed).unwrap_or(false);
            if wparam == 1 && intro {
                splash(hwnd);
            } else if !intro {
                show_now(hwnd);
            }
            0
        }
        crate::devtools::SENT => {
            crate::devtools::drain();
            0
        }
        WM_TIMER if wparam == crate::devtools::GRAB => {
            crate::devtools::grab_tick(hwnd);
            0
        }
        WM_TIMER if wparam == 13 => {
            unsafe { KillTimer(hwnd, 13) };
            show_now(hwnd);
            0
        }
        RELAYOUT => {
            with(|s| s.sizing = false);
            layout(hwnd);
            0
        }
        WM_SYSCOMMAND if wparam & 0xFFF0 == 0xF010 => {
            with(|s| {
                if s.tabs.len() == 1 {
                    s.carry = true;
                }
            });
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOVING => {
            if with(|s| s.carry) == Some(true) {
                let mut at = POINT { x: 0, y: 0 };
                unsafe { GetCursorPos(&mut at) };
                point_at(aim(hwnd, at));
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_EXITSIZEMOVE => {
            common(|c| c.stale = true);
            if with(|s| std::mem::replace(&mut s.carry, false)) == Some(true) {
                let mut at = POINT { x: 0, y: 0 };
                unsafe { GetCursorPos(&mut at) };
                drop_at(hwnd, at);
            }
            0
        }
        WM_WINDOWPOSCHANGING => {
            let pos = unsafe { &*(lparam as *const WINDOWPOS) };
            if pos.flags & SWP_NOMOVE == 0 && pos.flags & SWP_NOSIZE != 0 {
                let over = overlay();
                if !over.is_null() && unsafe { IsWindowVisible(over) } != 0 {
                    let mut frame = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                    let mut origin = POINT { x: 0, y: 0 };
                    unsafe {
                        GetWindowRect(hwnd, &mut frame);
                        ClientToScreen(hwnd, &mut origin);
                        SetWindowPos(over, std::ptr::null_mut(), pos.x + origin.x - frame.left, pos.y + origin.y - frame.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER);
                    }
                }
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_MOVE => {
            overlay::place();
            0
        }
        WM_NCCALCSIZE if wparam != 0 => unsafe {
            let params = lparam as *mut NCCALCSIZE_PARAMS;
            let top = (*params).rgrc[0].top;
            DefWindowProcW(hwnd, msg, wparam, lparam);
            let dpi = GetDpiForWindow(hwnd);
            let inset = if IsZoomed(hwnd) != 0 {
                GetSystemMetricsForDpi(SM_CYSIZEFRAME, dpi) + GetSystemMetricsForDpi(SM_CXPADDEDBORDER, dpi)
            } else {
                0
            };
            (*params).rgrc[0].top = top + inset;
            0
        },
        WM_NCHITTEST => unsafe {
            let hit = DefWindowProcW(hwnd, msg, wparam, lparam);
            if hit != HTCLIENT as LRESULT {
                return hit;
            }
            let mut at = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
            ScreenToClient(hwnd, &mut at);
            let k = scale(hwnd);
            let (w, _) = client(hwnd);
            let corner = (10.0 * k) as i32;
            if IsZoomed(hwnd) == 0 && at.y < (5.0 * k) as i32 {
                if at.x < corner {
                    HTTOPLEFT as LRESULT
                } else if at.x > w - corner {
                    HTTOPRIGHT as LRESULT
                } else {
                    HTTOP as LRESULT
                }
            } else if strip::caption(at.x, at.y, k) {
                HTCAPTION as LRESULT
            } else {
                HTCLIENT as LRESULT
            }
        },
        WM_GETMINMAXINFO => unsafe {
            let info = lparam as *mut MINMAXINFO;
            let k = scale(hwnd);
            (*info).ptMinTrackSize = POINT { x: (560.0 * k) as i32, y: (380.0 * k) as i32 };
            0
        },
        WM_NCACTIVATE if wparam == 0 && overlay::is_open() => unsafe { DefWindowProcW(hwnd, msg, 1, lparam) },
        WM_TIMER if wparam == 9 => unsafe {
            let front = GetForegroundWindow();
            let root = GetAncestor(front, GA_ROOTOWNER);
            if !SHELLS.with(|s| s.borrow().iter().any(|s| s.hwnd == root)) {
                BEFORE.with(|b| b.set(front));
                CLAIMED.with(|c| c.set(false));
            } else if GetAsyncKeyState(1) as u16 & 0x8001 != 0 {
                CLAIMED.with(|c| c.set(true));
            } else if !CLAIMED.with(|c| c.get()) {
                let before = BEFORE.with(|b| b.get());
                if !before.is_null() && IsWindow(before) != 0 {
                    SetForegroundWindow(before);
                }
            }
            0
        },
        WM_ACTIVATE => {
            if wparam & 0xFFFF != 0 {
                FRONT.with(|f| f.set(hwnd));
                close_panels();
            }
            tip::hide();
            let r = unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            if wparam & 0xFFFF != 0 && unsafe { IsIconic(hwnd) } == 0 {
                sync_sheet();
            }
            r
        }
        WM_SETFOCUS => {
            if let Some(host) = current().and_then(|b| b.host()) {
                host.set_focus(1);
            }
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN => {
            let down = |key: i32| unsafe { GetKeyState(key) } < 0;
            let (ctrl, shift, alt) = (down(0x11), down(0x10), down(0x12));
            if cmd::hotkey(wparam as i32, ctrl, shift, alt) || cmd::chrome_key(wparam as i32, ctrl, shift, alt) {
                return 0;
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_SYSCHAR if wparam != 0x20 => 0,
        WM_CHAR => {
            if let Some(c) = overlay::char_of(wparam).filter(|c| !c.is_control()) {
                overlay::open_with(&c.to_string());
            }
            0
        }
        WM_TIMER if wparam == 10 => {
            let done = with(|s| {
                let done = s.glide_at.elapsed().as_secs_f32() >= glide_span();
                if done {
                    s.glide.clear();
                }
                done
            })
            .unwrap_or(true);
            if done {
                unsafe { KillTimer(hwnd, 10) };
            }
            arrange();
            0
        }
        WM_TIMER if wparam == 12 => {
            unsafe { KillTimer(hwnd, 12) };
            preload_next(hwnd);
            0
        }
        WM_TIMER if wparam == 11 => {
            let now = with(|s| zoom_of(s)).unwrap_or(100);
            if with(|s| std::mem::replace(&mut s.zoom, now)) != Some(now) {
                strip::refresh();
            }
            0
        }
        WM_TIMER if wparam == 7 => {
            if windows().first() == Some(&hwnd) {
                store::flush_visits();
            }
            tick();
            0
        }
        WM_TIMER if wparam == 8 => {
            if windows().first() == Some(&hwnd) {
                measure();
                crate::update::tick();
            }
            0
        }
        WM_QUERYENDSESSION => {
            store::save_visits();
            common(|c| c.stale = true);
            save_session();
            1
        }
        WM_CLOSE => {
            if with(|s| s.closing) == Some(true) {
                return 0;
            }
            crate::devtools::close(hwnd);
            close_panels();
            let last = windows().len() <= 1;
            let normal = SHELLS.with(|s| s.borrow().iter().filter(|s| !s.closing && !s.private).count());
            let private = with(|s| s.private).unwrap_or(false);
            if last || (!private && normal <= 1) {
                store::save_visits();
                common(|c| c.stale = true);
                save_session();
                common(|c| {
                    c.quitting = last;
                    c.sealed = !last;
                });
            }
            with(|s| {
                s.closing = true;
                for space in s.spaces.iter_mut() {
                    let mut tabs = std::mem::take(&mut space.tabs);
                    s.tabs.append(&mut tabs);
                }
            });
            common(|c| c.stale = true);
            orphan(hwnd);
            let browsers =
                with(|s| s.tabs.iter().filter_map(|t| t.browser.clone()).collect::<Vec<_>>()).unwrap_or_default();
            if browsers.is_empty() {
                unsafe { PostMessageW(hwnd, FINISH, 0, 0) };
            }
            with(|s| s.tabs.retain(|t| t.browser.is_some()));
            for browser in browsers {
                if let Some(host) = browser.host() {
                    host.close_browser(1);
                }
            }
            0
        }
        FINISH => {
            unsafe { DestroyWindow(hwnd) };
            0
        }
        WM_DESTROY => {
            crate::devtools::window_gone(hwnd);
            paint::remove(hwnd);
            strip::forget(hwnd);
            let left = SHELLS.with(|s| {
                let mut s = s.borrow_mut();
                s.retain(|w| w.hwnd != hwnd);
                (s.len(), s.iter().find(|w| !w.closing).map(|w| w.hwnd))
            });
            FRONT.with(|f| {
                if f.get() == hwnd {
                    f.set(left.1.unwrap_or(std::ptr::null_mut()));
                }
            });
            if !SHELLS.with(|s| s.borrow().iter().any(|s| s.private)) {
                common(|c| c.ctx = None);
                crate::downloads::forget_private();
            }
            if left.0 == 0 {
                quit_message_loop();
            }
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
