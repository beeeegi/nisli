use std::ptr::{null, null_mut};
use std::sync::Mutex;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const NIGHT: u32 = rgb(0x0F, 0x14, 0x1A);
const PANEL: u32 = rgb(0x1B, 0x23, 0x2C);
const FOG: u32 = rgb(0x9A, 0xAE, 0xC6);
const VAPOR: u32 = rgb(0xEB, 0xEF, 0xF4);
const LANTERN: u32 = rgb(0xF4, 0xC9, 0x8E);
const LANTERN_HI: u32 = rgb(0xFF, 0xDB, 0xA9);

const W: i32 = 560;
const H: i32 = 380;
const DONE: u32 = WM_APP + 1;
const TICK: usize = 1;

const B_PRIMARY: i32 = 1;
const B_SECOND: i32 = 2;
const B_CHECK0: i32 = 3;
const B_CHECK1: i32 = 4;
const B_CLOSE: i32 = 5;

const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    r as u32 | (g as u32) << 8 | (b as u32) << 16
}

struct State {
    uninstall: bool,
    page: u8,
    progress: f32,
    shown: f32,
    checks: [bool; 2],
    hover: i32,
    error: String,
    tick: u32,
    scale: f32,
}

static STATE: Mutex<State> = Mutex::new(State { uninstall: false, page: 0, progress: 0.0, shown: 0.0, checks: [true, true], hover: 0, error: String::new(), tick: 0, scale: 1.0 });

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn px(v: i32, scale: f32) -> i32 {
    (v as f32 * scale).round() as i32
}

fn rect(x: i32, y: i32, w: i32, h: i32, scale: f32) -> RECT {
    RECT { left: px(x, scale), top: px(y, scale), right: px(x + w, scale), bottom: px(y + h, scale) }
}

fn inside(r: &RECT, x: i32, y: i32) -> bool {
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn regions(s: &State) -> Vec<(i32, RECT)> {
    let k = s.scale;
    let mut out = vec![(B_CLOSE, rect(W - 52, 14, 36, 32, k))];
    match s.page {
        0 => {
            out.push((B_PRIMARY, rect(W - 40 - 132, H - 40 - 42, 132, 42, k)));
            out.push((B_SECOND, rect(W - 40 - 132 - 104, H - 40 - 42, 96, 42, k)));
            out.push((B_CHECK0, rect(40, 214, W - 80, 26, k)));
            if !s.uninstall {
                out.push((B_CHECK1, rect(40, 246, W - 80, 26, k)));
            }
        }
        2 => {
            out.push((B_PRIMARY, rect(W - 40 - 132, H - 40 - 42, 132, 42, k)));
            if !s.uninstall {
                out.push((B_CHECK1, rect(40, 214, W - 80, 26, k)));
            }
        }
        3 => out.push((B_PRIMARY, rect(W - 40 - 132, H - 40 - 42, 132, 42, k))),
        _ => {}
    }
    out
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |v: u32, sh: u32| ((v >> sh) & 0xFF) as f32;
    let m = |sh: u32| (ch(a, sh) + (ch(b, sh) - ch(a, sh)) * t).round() as u32;
    m(0) | m(8) << 8 | m(16) << 16
}

unsafe fn fill(dc: HDC, r: &RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, r, brush);
    DeleteObject(brush as _);
}

unsafe fn round(dc: HDC, r: &RECT, radius: i32, fillc: u32, line: Option<u32>) {
    let brush = CreateSolidBrush(fillc);
    let pen = match line {
        Some(c) => CreatePen(PS_SOLID, 1, c),
        None => GetStockObject(NULL_PEN) as _,
    };
    let (ob, op) = (SelectObject(dc, brush as _), SelectObject(dc, pen as _));
    RoundRect(dc, r.left, r.top, r.right + 1, r.bottom + 1, radius, radius);
    SelectObject(dc, ob);
    SelectObject(dc, op);
    DeleteObject(brush as _);
    if line.is_some() {
        DeleteObject(pen as _);
    }
}

unsafe fn font(height: i32, weight: i32, scale: f32) -> HFONT {
    CreateFontW(-px(height, scale), 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, 5, 0, wide("Segoe UI").as_ptr())
}

unsafe fn text(dc: HDC, f: HFONT, s: &str, r: &RECT, color: u32, flags: u32) {
    let old = SelectObject(dc, f as _);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as i32);
    let mut r2 = *r;
    DrawTextW(dc, wide(s).as_ptr(), -1, &mut r2, flags);
    SelectObject(dc, old);
}

unsafe fn paint(hwnd: HWND) {
    let mut ps: PAINTSTRUCT = std::mem::zeroed();
    let screen = BeginPaint(hwnd, &mut ps);
    let s = STATE.lock().unwrap();
    let k = s.scale;
    let (w, h) = (px(W, k), px(H, k));
    let dc = CreateCompatibleDC(screen);
    let bmp = CreateCompatibleBitmap(screen, w, h);
    let old_bmp = SelectObject(dc, bmp as _);
    for y in 0..h {
        let t = y as f32 / h as f32;
        fill(dc, &RECT { left: 0, top: y, right: w, bottom: y + 1 }, mix(NIGHT, PANEL, t * 0.8));
    }
    let pulse = ((s.tick as f32 * 0.06).sin() * 0.5 + 0.5) * 0.25 + 0.75;
    let (cx, cy) = (px(76, k), px(80, k));
    for i in (1..=16).rev() {
        let r = px((i * 11) as i32, k) as f32 * (0.9 + 0.1 * pulse);
        let r = r as i32;
        let t = (1.0 - i as f32 / 16.0).powf(2.2) * 0.34 * pulse;
        let c = mix(mix(NIGHT, PANEL, 0.2), LANTERN, t);
        let brush = CreateSolidBrush(c);
        let ob = SelectObject(dc, brush as _);
        let op = SelectObject(dc, GetStockObject(NULL_PEN) as _);
        Ellipse(dc, cx - r, cy - r, cx + r, cy + r);
        SelectObject(dc, ob);
        SelectObject(dc, op);
        DeleteObject(brush as _);
    }
    let hinst = GetModuleHandleW(null());
    let icon = LoadImageW(hinst, 1 as _, IMAGE_ICON, px(64, k), px(64, k), 0);
    if !icon.is_null() {
        DrawIconEx(dc, px(44, k), px(48, k), icon as _, px(64, k), px(64, k), 0, null_mut(), DI_NORMAL);
        DestroyIcon(icon as _);
    }
    let title = font(40, 300, k);
    let body = font(15, 400, k);
    let small = font(13, 400, k);
    let semi = font(15, 600, k);
    text(dc, title, "nisli", &rect(128, 44, 300, 52, k), VAPOR, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let tag = if s.uninstall { "goodbye for now" } else { "a quiet browser, built in rust" };
    text(dc, small, tag, &rect(131, 94, 380, 22, k), FOG, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
    let hot = s.hover;
    match s.page {
        0 => {
            let (head, line) = if s.uninstall {
                ("Remove Nisli?".to_string(), "This takes the browser off your computer.".to_string())
            } else {
                (format!("Install Nisli {}", crate::VERSION), format!("Goes into {}", crate::install_dir().display()))
            };
            text(dc, semi, &head, &rect(40, 150, W - 80, 24, k), VAPOR, DT_LEFT | DT_SINGLELINE);
            text(dc, small, &line, &rect(40, 178, W - 80, 22, k), FOG, DT_LEFT | DT_SINGLELINE | DT_END_ELLIPSIS | DT_PATH_ELLIPSIS);
        }
        1 => {
            let head = if s.uninstall { "Removing" } else { "Installing" };
            text(dc, semi, head, &rect(40, 150, W - 80, 24, k), VAPOR, DT_LEFT | DT_SINGLELINE);
            text(dc, small, "Just a moment.", &rect(40, 178, W - 80, 22, k), FOG, DT_LEFT | DT_SINGLELINE);
            let track = rect(40, 226, W - 80, 8, k);
            round(dc, &track, px(8, k), PANEL, None);
            let full = track.right - track.left;
            let fillw = ((full as f32) * s.shown.clamp(0.0, 1.0)) as i32;
            if fillw > px(8, k) {
                round(dc, &RECT { left: track.left, top: track.top, right: track.left + fillw, bottom: track.bottom }, px(8, k), LANTERN, None);
            }
        }
        2 => {
            let head = if s.uninstall { "Nisli was removed" } else { "Nisli is ready" };
            let line = if s.uninstall { "Thanks for trying it." } else { "Set it as your default in Windows Settings > Default apps." };
            text(dc, semi, head, &rect(40, 150, W - 80, 24, k), VAPOR, DT_LEFT | DT_SINGLELINE);
            text(dc, small, line, &rect(40, 178, W - 80, 22, k), FOG, DT_LEFT | DT_SINGLELINE);
        }
        _ => {
            text(dc, semi, "Something went wrong", &rect(40, 150, W - 80, 24, k), rgb(0xF0, 0x9A, 0x8E), DT_LEFT | DT_SINGLELINE);
            text(dc, small, &s.error, &rect(40, 178, W - 80, 60, k), FOG, DT_LEFT | DT_WORDBREAK);
        }
    }
    for (id, r) in regions(&s) {
        let on = hot == id;
        match id {
            B_PRIMARY => {
                let label = match (s.page, s.uninstall) {
                    (0, false) => "Install",
                    (0, true) => "Remove",
                    (2, _) => "Finish",
                    _ => "Close",
                };
                round(dc, &r, px(14, k), if on { LANTERN_HI } else { LANTERN }, None);
                text(dc, semi, label, &r, NIGHT, DT_CENTER | DT_SINGLELINE | DT_VCENTER);
            }
            B_SECOND => text(dc, body, "Cancel", &r, if on { VAPOR } else { FOG }, DT_CENTER | DT_SINGLELINE | DT_VCENTER),
            B_CHECK0 | B_CHECK1 => {
                let idx = if id == B_CHECK0 { 0 } else { 1 };
                let on_state = s.checks[idx];
                let boxr = RECT { left: r.left, top: r.top + px(3, k), right: r.left + px(20, k), bottom: r.top + px(23, k) };
                round(dc, &boxr, px(6, k), if on_state { LANTERN } else { PANEL }, Some(if on || on_state { LANTERN } else { FOG }));
                if on_state {
                    let pen = CreatePen(PS_SOLID, px(2, k).max(2), NIGHT);
                    let op = SelectObject(dc, pen as _);
                    MoveToEx(dc, boxr.left + px(5, k), boxr.top + px(10, k), null_mut());
                    LineTo(dc, boxr.left + px(9, k), boxr.top + px(14, k));
                    LineTo(dc, boxr.left + px(15, k), boxr.top + px(6, k));
                    SelectObject(dc, op);
                    DeleteObject(pen as _);
                }
                let label = match (id, s.uninstall, s.page) {
                    (B_CHECK0, true, _) => "Also delete my data (history, bookmarks, logins)",
                    (B_CHECK0, false, _) => "Add a desktop shortcut",
                    _ => "Open Nisli when I finish",
                };
                text(dc, body, label, &RECT { left: r.left + px(30, k), top: r.top, right: r.right, bottom: r.bottom }, if on { VAPOR } else { rgb(0xC7, 0xD2, 0xE0) }, DT_LEFT | DT_SINGLELINE | DT_VCENTER);
            }
            _ => {
                let c = if on { VAPOR } else { FOG };
                let pen = CreatePen(PS_SOLID, px(2, k).max(2), c);
                let op = SelectObject(dc, pen as _);
                let (mx, my) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
                let d = px(6, k);
                MoveToEx(dc, mx - d, my - d, null_mut());
                LineTo(dc, mx + d, my + d);
                MoveToEx(dc, mx + d, my - d, null_mut());
                LineTo(dc, mx - d, my + d);
                SelectObject(dc, op);
                DeleteObject(pen as _);
            }
        }
    }
    for f in [title, body, small, semi] {
        DeleteObject(f as _);
    }
    BitBlt(screen, 0, 0, w, h, dc, 0, 0, SRCCOPY);
    SelectObject(dc, old_bmp);
    DeleteObject(bmp as _);
    DeleteDC(dc);
    EndPaint(hwnd, &ps);
}

fn start_work(hwnd: HWND) {
    let (uninstall, desktop) = {
        let mut s = STATE.lock().unwrap();
        s.page = 1;
        s.progress = 0.0;
        s.shown = 0.0;
        (s.uninstall, s.checks[0])
    };
    let target = hwnd as usize;
    std::thread::spawn(move || {
        let outcome = if uninstall {
            let r = crate::start_removal(desktop);
            for i in 1..=10 {
                std::thread::sleep(std::time::Duration::from_millis(70));
                STATE.lock().unwrap().progress = i as f32 / 10.0;
            }
            r
        } else {
            crate::do_install(desktop, &|p| STATE.lock().unwrap().progress = p)
        };
        {
            let mut s = STATE.lock().unwrap();
            match &outcome {
                Ok(()) => {
                    s.progress = 1.0;
                    s.page = 2;
                }
                Err(e) => {
                    s.error = e.clone();
                    s.page = 3;
                }
            }
        }
        unsafe {
            PostMessageW(target as HWND, DONE, 0, 0);
        }
    });
}

fn press(hwnd: HWND, id: i32) {
    let (page, uninstall, open_after) = {
        let mut s = STATE.lock().unwrap();
        match id {
            B_CHECK0 => s.checks[0] = !s.checks[0],
            B_CHECK1 => s.checks[1] = !s.checks[1],
            _ => {}
        }
        (s.page, s.uninstall, s.checks[1])
    };
    unsafe {
        match id {
            B_PRIMARY if page == 0 => start_work(hwnd),
            B_PRIMARY => {
                if page == 2 && !uninstall && open_after {
                    crate::launch_app();
                }
                DestroyWindow(hwnd);
            }
            B_SECOND | B_CLOSE if page != 1 => {
                DestroyWindow(hwnd);
            }
            _ => {}
        }
        InvalidateRect(hwnd, null(), 0);
    }
}

fn which(x: i32, y: i32) -> i32 {
    let s = STATE.lock().unwrap();
    regions(&s).into_iter().find(|(_, r)| inside(r, x, y)).map(|(id, _)| id).unwrap_or(0)
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => {
            paint(hwnd);
            0
        }
        WM_ERASEBKGND => 1,
        WM_TIMER => {
            let mut s = STATE.lock().unwrap();
            s.tick += 1;
            let goal = s.progress;
            s.shown += (goal - s.shown) * 0.25;
            drop(s);
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_NCHITTEST => {
            let mut pt = windows_sys::Win32::Foundation::POINT { x: (lp & 0xFFFF) as i16 as i32, y: ((lp >> 16) & 0xFFFF) as i16 as i32 };
            ScreenToClient(hwnd, &mut pt);
            let s = STATE.lock().unwrap();
            let k = s.scale;
            if pt.y < px(56, k) && pt.x < px(W - 56, k) {
                HTCAPTION as LRESULT
            } else {
                HTCLIENT as LRESULT
            }
        }
        WM_MOUSEMOVE => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let id = which(x, y);
            let changed = {
                let mut s = STATE.lock().unwrap();
                let c = s.hover != id;
                s.hover = id;
                c
            };
            if changed {
                SetCursor(LoadCursorW(null_mut(), if id != 0 { IDC_HAND } else { IDC_ARROW }));
            }
            0
        }
        WM_SETCURSOR => {
            let hover = STATE.lock().unwrap().hover;
            SetCursor(LoadCursorW(null_mut(), if hover != 0 { IDC_HAND } else { IDC_ARROW }));
            1
        }
        WM_LBUTTONUP => {
            let (x, y) = ((lp & 0xFFFF) as i16 as i32, ((lp >> 16) & 0xFFFF) as i16 as i32);
            let id = which(x, y);
            if id != 0 {
                press(hwnd, id);
            }
            0
        }
        WM_KEYDOWN => {
            let page = STATE.lock().unwrap().page;
            if wp == 0x1B && page != 1 {
                DestroyWindow(hwnd);
            } else if wp == 0x0D && (page == 0 || page == 2 || page == 3) {
                press(hwnd, B_PRIMARY);
            }
            0
        }
        DONE => {
            InvalidateRect(hwnd, null(), 0);
            0
        }
        WM_CLOSE => {
            if STATE.lock().unwrap().page != 1 {
                DestroyWindow(hwnd);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub fn run(uninstall: bool) {
    unsafe {
        SetProcessDPIAware();
        let screen = GetDC(null_mut());
        let scale = GetDeviceCaps(screen, LOGPIXELSX as i32) as f32 / 96.0;
        let (sw, sh) = (GetDeviceCaps(screen, HORZRES as i32), GetDeviceCaps(screen, VERTRES as i32));
        ReleaseDC(null_mut(), screen);
        {
            let mut s = STATE.lock().unwrap();
            s.uninstall = uninstall;
            s.scale = scale;
            s.checks = [!uninstall, true];
        }
        let hinst = GetModuleHandleW(null());
        let class = wide("NisliSetup");
        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinst,
            hIcon: LoadImageW(hinst, 1 as _, IMAGE_ICON, 0, 0, LR_DEFAULTSIZE) as _,
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class.as_ptr(),
        };
        RegisterClassW(&wc);
        let (w, h) = (px(W, scale), px(H, scale));
        let hwnd = CreateWindowExW(WS_EX_APPWINDOW, class.as_ptr(), wide("Nisli setup").as_ptr(), WS_POPUP | WS_VISIBLE, (sw - w) / 2, (sh - h) / 2, w, h, null_mut(), null_mut(), hinst, null());
        if hwnd.is_null() {
            return;
        }
        SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, w + 1, h + 1, px(28, scale), px(28, scale)), 1);
        SetTimer(hwnd, TICK, 33, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}
