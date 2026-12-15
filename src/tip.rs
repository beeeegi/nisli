use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicIsize, Ordering};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateFontW, CreateSolidBrush, DeleteObject, DrawTextW, EndPaint, FillRect, GetDC, GetMonitorInfoW, InvalidateRect,
    MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromPoint, PAINTSTRUCT, ReleaseDC, SelectObject, SetBkMode, SetTextColor,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

static WINDOW: AtomicIsize = AtomicIsize::new(0);

thread_local! {
    static TEXT: RefCell<Vec<u16>> = const { RefCell::new(Vec::new()) };
    static DPI: Cell<i32> = const { Cell::new(96) };
}

fn window() -> HWND {
    WINDOW.load(Ordering::Relaxed) as HWND
}

pub fn create() {
    if !window().is_null() {
        return;
    }
    let hwnd = unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: std::ptr::null_mut(),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: w!("NisliTip"),
        };
        RegisterClassW(&class);
        let hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT | WS_EX_TOPMOST,
            w!("NisliTip"),
            w!(""),
            WS_POPUP,
            0,
            0,
            10,
            10,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        );
        let round: i32 = 3;
        let rim: u32 = 0x00403830;
        DwmSetWindowAttribute(hwnd, 33, (&round as *const i32).cast(), 4);
        DwmSetWindowAttribute(hwnd, 34, (&rim as *const u32).cast(), 4);
        hwnd
    };
    WINDOW.store(hwnd as isize, Ordering::Relaxed);
}

fn font(dpi: i32) -> *mut core::ffi::c_void {
    unsafe { CreateFontW(-(13 * dpi / 96), 0, 0, 0, 400, 0, 0, 0, 1, 0, 0, 5, 0, w!("Segoe UI Variable Text")) }
}

pub fn show(text: &str, x: i32, y: i32) {
    place(text, x, y, false);
}

pub fn show_left(text: &str, right: i32, y: i32) {
    place(text, right, y, true);
}

fn place(text: &str, mut x: i32, mut y: i32, left: bool) {
    let hwnd = window();
    if hwnd.is_null() || text.is_empty() {
        return;
    }
    let short: String = if text.chars().count() > 70 { text.chars().take(69).chain(std::iter::once('…')).collect() } else { text.to_string() };
    let wide: Vec<u16> = short.encode_utf16().collect();
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mon = unsafe { MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST) };
    let (mut dx, mut dy) = (96, 96);
    unsafe { GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy) };
    let dpi = dx.max(96) as i32;
    unsafe {
        let dc = GetDC(hwnd);
        let face = font(dpi);
        let old = SelectObject(dc, face);
        DrawTextW(dc, wide.as_ptr(), wide.len() as i32, &mut rc, 0x400 | 0x20 | 0x800);
        SelectObject(dc, old);
        DeleteObject(face);
        ReleaseDC(hwnd, dc);
    }
    let (w, h) = (rc.right - rc.left + 20 * dpi / 96, rc.bottom - rc.top + 12 * dpi / 96);
    if left {
        x -= w;
    }
    let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
    info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    if unsafe { GetMonitorInfoW(mon, &mut info) } != 0 {
        let r = info.rcWork;
        x = x.min(r.right - w).max(r.left);
        y = y.min(r.bottom - h).max(r.top);
    }
    TEXT.with(|t| *t.borrow_mut() = wide);
    DPI.with(|d| d.set(dpi));
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
        InvalidateRect(hwnd, std::ptr::null(), 1);
    }
}

pub fn hide() {
    let hwnd = window();
    if !hwnd.is_null() {
        unsafe { ShowWindow(hwnd, SW_HIDE) };
    }
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
            GetClientRect(hwnd, &mut rc);
            let brush = CreateSolidBrush(0x002E2622);
            FillRect(dc, &rc, brush);
            DeleteObject(brush);
            let face = font(DPI.with(|d| d.get()));
            let old = SelectObject(dc, face);
            SetBkMode(dc, 1);
            SetTextColor(dc, 0x00F7F1EE);
            TEXT.with(|t| {
                let t = t.borrow();
                DrawTextW(dc, t.as_ptr(), t.len() as i32, &mut rc, 0x1 | 0x4 | 0x20 | 0x800);
            });
            SelectObject(dc, old);
            DeleteObject(face);
            EndPaint(hwnd, &ps);
            0
        },
        WM_ERASEBKGND => 1,
        WM_NCHITTEST => HTTRANSPARENT as LRESULT,
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
