use crate::bar::{self, Outcome};
use crate::cmd::{self, Cmd};
use crate::paint::{self, DIM, DONE, FAINT, INK, Label, Picture, Quad, RAISED, Scene, tone, warm, white};
use crate::strip::{self, RailHit, RailZone, Side};
use crate::{panel, shell, store, tip};
use std::cell::{Cell, RefCell};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{ClientToScreen, CombineRgn, CreateRectRgn, DeleteObject, RGN_OR, ScreenToClient, SetWindowRgn};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForWindow;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetCapture, GetKeyState, ReleaseCapture, SetCapture, SetFocus, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::WindowsAndMessaging::*;
use windows_sys::w;

const WM_MOUSELEAVE: u32 = 0x02A3;

pub struct Item {
    pub text: String,
    pub note: String,
    pub cmd: Cmd,
    pub rule: bool,
    pub icon: u64,
}

struct Menu {
    items: Vec<Item>,
    hover: Option<usize>,
    zones: Vec<[f32; 4]>,
    at: [f32; 2],
    right: bool,
    width: f32,
}

struct Shore {
    hover: Option<RailHit>,
    zones: Vec<RailZone>,
    leaving: bool,
}

thread_local! {
    static MENU: RefCell<Menu> = const {
        RefCell::new(Menu { items: Vec::new(), hover: None, zones: Vec::new(), at: [0.0, 0.0], right: false, width: 260.0 })
    };
    static SHORE: RefCell<Shore> = const { RefCell::new(Shore { hover: None, zones: Vec::new(), leaving: false }) };
    static OFFER: RefCell<Option<(HWND, [f32; 4], Cmd)>> = const { RefCell::new(None) };
    static HOLD: Cell<bool> = const { Cell::new(false) };
    static SOUGHT: RefCell<String> = const { RefCell::new(String::new()) };
    static NUDGE: Cell<bool> = const { Cell::new(false) };
    static HIGH: Cell<u16> = const { Cell::new(0) };
}

pub fn relayout() {
    if panel::active() && is_open() {
        panel::draw();
    } else if paint::edit(|s| s.menu.open).unwrap_or(false) {
        draw_menu();
    }
    if shore_shown() {
        draw_shore();
    }
}

pub fn intro_on() -> bool {
    paint::edit(|s| s.intro_armed).unwrap_or(false)
}

pub fn intro() {
    let hwnd = window();
    if hwnd.is_null() {
        return;
    }
    let ok = paint::edit(|s| {
        s.intro_armed = true;
        s.intro = None;
        s.intro_clock = 0.0;
        s.intro_last = None;
        s.skip = 0.0;
    });
    if cfg!(debug_assertions) && std::env::var_os("NISLI_PROF").is_some() {
        println!("intro armed {:?} overlay visible {}", ok.is_some(), unsafe { IsWindowVisible(hwnd) });
    }
    place();
    mask();
    unsafe { SetTimer(hwnd, 25, 60, None) };
}

pub fn splash() {
    let (hwnd, owner) = (window(), owner());
    if hwnd.is_null() || owner.is_null() {
        return;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut origin = POINT { x: 0, y: 0 };
    unsafe {
        GetClientRect(owner, &mut rc);
        ClientToScreen(owner, &mut origin);
        let (w, h) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
        paint::edit(|s| s.over_size = (w as u32, h as u32));
        SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
        SetWindowPos(hwnd, HWND_TOP, origin.x, origin.y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}

pub fn intro_skip() -> bool {
    paint::edit(|s| {
        if !s.intro_armed {
            return false;
        }
        let t = s.intro_clock + s.skip;
        if t < 1.35 {
            s.skip += 1.35 - t;
        }
        true
    })
    .unwrap_or(false)
}

fn intro_tick() {
    let done = paint::edit(|s| {
        let t = s.intro.map(|_| s.intro_clock + s.skip);
        if s.intro_armed && t.is_some_and(|t| t >= paint::INTRO) && !(cfg!(debug_assertions) && std::env::var_os("NISLI_INTRO_AT").is_some()) {
            s.intro_armed = false;
            s.intro = None;
            s.menu_dirty = true;
            return true;
        }
        !s.intro_armed
    })
    .unwrap_or(true);
    let parting = paint::edit(|s| s.intro.is_some() && s.intro_clock + s.skip >= 1.27).unwrap_or(false);
    if parting || done {
        shell::reveal_pending(owner());
    }
    if done {
        mask();
        shell::intro_done();
    } else {
        unsafe { SetTimer(window(), 25, 60, None) };
    }
}

pub fn finding() -> bool {
    paint::edit(|s| s.find && s.bar.open).unwrap_or(false)
}

pub fn open_find() {
    if finding() {
        paint::edit(|s| {
            s.chosen = !s.text.is_empty();
            s.mark = None;
            s.caret = s.text.len();
        });
        show();
        return;
    }
    panel::clear();
    crate::engine::ctx_drop();
    place();
    let text = SOUGHT.with(|t| t.borrow().clone());
    paint::edit(|s| {
        s.sheet = false;
        s.menu.set(false);
        s.shore.set(false);
        s.bar.set(true);
        s.find = true;
        s.found = (0, 0);
        s.text = text.clone();
        s.caret = text.len();
        s.mark = None;
        s.chosen = !text.is_empty();
    });
    bar::suggest();
    show();
}

pub fn sought(text: &str) {
    SOUGHT.with(|t| *t.borrow_mut() = text.to_string());
    NUDGE.set(!text.is_empty());
}

pub fn find_step(forward: bool) {
    let text = SOUGHT.with(|t| t.borrow().clone());
    if text.is_empty() {
        return open_find();
    }
    if !finding() {
        open_find();
    }
    shell::find(&text, forward, true);
}

pub fn found(at: i32, count: i32) {
    paint::edit(|s| s.found = (at, count));
    if at == 0 && count > 0 && NUDGE.replace(false) {
        let text = SOUGHT.with(|t| t.borrow().clone());
        shell::find(&text, true, true);
    }
}

pub fn end_find() -> bool {
    if !finding() {
        return false;
    }
    close();
    true
}

fn find_rect() -> Option<[i32; 4]> {
    paint::edit(|s| {
        if !s.find || !(s.bar.open || s.bar.value() > 0.001) || s.menu.open || s.shore.open || s.veil.open || s.veil.value() > 0.001 {
            return None;
        }
        let g = paint::bar_box(paint::anchor_of(s), s.scale, 0);
        let m = 40.0 * s.scale;
        Some([(g.x - m) as i32, (g.y - m) as i32, (g.w + m * 2.0) as i32, (g.h + m * 2.0) as i32])
    })
    .flatten()
}

fn window() -> HWND {
    shell::overlay()
}

fn owner() -> HWND {
    shell::window()
}

pub fn create(owner: HWND) -> HWND {
    unsafe {
        let instance = GetModuleHandleW(std::ptr::null());
        let class = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: instance,
            hIcon: std::ptr::null_mut(),
            hCursor: LoadCursorW(std::ptr::null_mut(), IDC_ARROW),
            hbrBackground: std::ptr::null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: w!("NisliOverlay"),
        };
        RegisterClassW(&class);
        CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP,
            w!("NisliOverlay"),
            w!(""),
            WS_POPUP,
            0,
            0,
            16,
            16,
            owner,
            std::ptr::null_mut(),
            instance,
            std::ptr::null(),
        )
    }
}

fn bar_open() -> bool {
    paint::edit(|s| s.bar.open).unwrap_or(false)
}

fn shore_shown() -> bool {
    paint::edit(|s| s.shore.open).unwrap_or(false)
}

pub fn is_open() -> bool {
    paint::edit(|s| s.bar.open || s.menu.open).unwrap_or(false)
}

fn busy() -> bool {
    paint::edit(|s| {
        s.intro_armed
            || s.bar.open
            || s.menu.open
            || s.shore.open
            || s.veil.open
            || s.bar.value() > 0.001
            || s.menu.value() > 0.001
            || s.shore.value() > 0.001
            || s.veil.value() > 0.001
    })
    .unwrap_or(false)
}

pub fn mask() {
    let hwnd = window();
    if hwnd.is_null() {
        return;
    }
    unsafe {
        let find = find_rect();
        let tabbed = panel::settings_open() && paint::edit(|s| !s.bar.open && !s.shore.open && !s.veil.open && s.bar.value() < 0.001 && s.veil.value() < 0.001).unwrap_or(false);
        if busy() && !tabbed && find.is_none() {
            SetWindowRgn(hwnd, std::ptr::null_mut(), 1);
            return;
        }
        let r = find.unwrap_or([0; 4]);
        let region = CreateRectRgn(r[0], r[1], r[0] + r[2], r[1] + r[3]);
        if tabbed {
            let s = shell::stage();
            let part = CreateRectRgn(s[0] as i32, s[1] as i32, (s[0] + s[2]) as i32, (s[1] + s[3]) as i32);
            CombineRgn(region, region, part, RGN_OR);
            DeleteObject(part);
        }
        for (card, r, _) in shell::cards() {
            let r = r + 2;
            for (x, y) in [(card[0], card[1]), (card[0] + card[2] - r, card[1]), (card[0], card[1] + card[3] - r), (card[0] + card[2] - r, card[1] + card[3] - r)] {
                let corner = CreateRectRgn(x, y, x + r, y + r);
                CombineRgn(region, region, corner, RGN_OR);
                DeleteObject(corner);
            }
        }
        let (toast, rest) =
            paint::edit(|s| ((s.toast.open || s.toast.value() > 0.001).then_some(s.toast_rect), s.rest_rect)).unwrap_or((None, [0; 4]));
        for r in toast.into_iter().chain(find.is_none().then_some(rest)) {
            if r[2] > 0 && r[3] > 0 {
                let part = CreateRectRgn(r[0], r[1], r[0] + r[2], r[1] + r[3]);
                CombineRgn(region, region, part, RGN_OR);
                DeleteObject(part);
            }
        }
        SetWindowRgn(hwnd, region, 1);
    }
}

pub fn toast(text: &str) {
    notice(text, None);
}

pub fn offer(text: &str, button: &str, cmd: Cmd) {
    notice(text, Some((button, cmd)));
}

pub fn short_host(host: &str) -> String {
    let mut at = 0;
    while host[at..].chars().count() > 40 {
        match host[at..].find('.') {
            Some(dot) if host[at + dot + 1..].contains('.') => at += dot + 1,
            _ => break,
        }
    }
    if at > 0 { format!("\u{2026}{}", &host[at..]) } else { host.to_string() }
}

fn notice(text: &str, action: Option<(&str, Cmd)>) {
    let hwnd = window();
    if action.is_some() || offering(hwnd) {
        drop_offer();
    }
    if hwnd.is_null() || text.is_empty() {
        return;
    }
    place();
    let Some((size, k)) = paint::edit(|s| (s.over_size, s.scale)) else {
        return;
    };
    let (w, h) = (size.0 as f32, size.1 as f32);
    let bw = action.as_ref().map(|(name, _)| (strip::est(name, 12.5 * k) * 1.1 + 30.0 * k).round()).unwrap_or(0.0);
    let tw = ((text.chars().count() as f32 * 7.1 + 36.0) * k + if bw > 0.0 { bw + 10.0 * k } else { 0.0 }).min(w - 40.0 * k).max(60.0 * k);
    let rect = [((w - tw) / 2.0).round(), (h - 64.0 * k).round(), tw, 38.0 * k];
    let mut scene = Scene::default();
    scene.quads.push(Quad {
        rect: [rect[0] + 8.0 * k, rect[1] + 12.0 * k, tw - 16.0 * k, 34.0 * k],
        fill: [0.0, 0.0, 0.0, 0.62],
        radius: 12.0 * k,
        soft: 22.0 * k,
        ..Default::default()
    });
    scene.quads.push(Quad { rect, fill: tone(RAISED, 0.97), line: white(0.14), radius: 12.0 * k, border: 1.0, ..Default::default() });
    let long = action.is_some();
    match action {
        Some((name, cmd)) => {
            scene.labels.push(Label { text: text.to_string(), x: rect[0] + 18.0 * k, y: rect[1] + 19.0 * k, size: 13.5 * k, color: INK, width: tw - bw - 34.0 * k, ..Default::default() });
            let button = [(rect[0] + tw - bw - 6.0 * k).round(), (rect[1] + 6.0 * k).round(), bw, (26.0 * k).round()];
            scene.quads.push(Quad { rect: button, fill: tone(warm(), 1.0), radius: (8.0 * k).round(), ..Default::default() });
            scene.labels.push(Label { text: name.to_string(), x: button[0] + bw / 2.0, y: button[1] + button[3] / 2.0, size: 12.5 * k, color: [18, 22, 28, 255], width: bw, bold: true, side: 3, ..Default::default() });
            OFFER.with(|o| *o.borrow_mut() = Some((hwnd, button, cmd)));
        }
        None => scene.labels.push(Label {
            text: text.to_string(),
            x: rect[0] + tw / 2.0,
            y: rect[1] + 19.0 * k,
            size: 13.5 * k,
            color: INK,
            width: tw - 20.0 * k,
            side: 3,
            ..Default::default()
        }),
    }
    paint::edit(|s| {
        s.toast_scene = scene;
        s.toast_rect = [(rect[0] - 16.0 * k) as i32, (rect[1] - 8.0 * k) as i32, (tw + 32.0 * k) as i32, (72.0 * k) as i32];
        s.toast.set(true);
        s.menu_dirty = true;
    });
    mask();
    unsafe { SetTimer(hwnd, 21, if long { 20000 } else { 2900 }, None) };
}

fn drop_offer() {
    if let Some((_, _, Cmd::AllowNotify)) = OFFER.with(|o| o.borrow_mut().take()) {
        crate::engine::notify_dismiss();
    }
}

fn offering(hwnd: HWND) -> bool {
    OFFER.with(|o| o.borrow().as_ref().is_some_and(|o| o.0 == hwnd))
}

fn offered(x: i32, y: i32) -> bool {
    let hwnd = window();
    OFFER.with(|o| o.borrow().as_ref().is_some_and(|(at, r, _)| *at == hwnd && x as f32 >= r[0] && (x as f32) < r[0] + r[2] && y as f32 >= r[1] && (y as f32) < r[1] + r[3]))
}

fn over_offer() -> bool {
    let mut at = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut at);
        ScreenToClient(window(), &mut at);
    }
    offered(at.x, at.y)
}

fn run_offer() {
    let cmd = OFFER.with(|o| o.borrow_mut().take()).map(|(_, _, cmd)| cmd);
    paint::edit(|s| {
        s.toast.set(false);
        s.menu_dirty = true;
    });
    if let Some(cmd) = cmd {
        cmd::run(cmd);
    }
}

pub fn veil(text: &str, icon: &str) {
    let hwnd = window();
    if hwnd.is_null() {
        return;
    }
    place();
    paint::edit(|s| {
        s.veil_text = text.to_string();
        s.veil_icon = icon.to_string();
        s.veil.set(true);
        s.menu_dirty = true;
    });
    mask();
    if !(cfg!(debug_assertions) && std::env::var_os("NISLI_HOLD").is_some()) {
        unsafe { SetTimer(hwnd, 22, 430, None) };
    }
}

pub fn place() {
    let (hwnd, owner) = (window(), owner());
    if hwnd.is_null() || owner.is_null() {
        return;
    }
    let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    let mut origin = POINT { x: 0, y: 0 };
    let scale = unsafe {
        GetClientRect(owner, &mut rc);
        ClientToScreen(owner, &mut origin);
        GetDpiForWindow(owner) as f32 / 96.0
    };
    let (w, h) = ((rc.right - rc.left).max(1), (rc.bottom - rc.top).max(1));
    paint::edit(|s| {
        s.over_size = (w as u32, h as u32);
        s.scale = scale;
    });
    unsafe {
        SetWindowPos(hwnd, std::ptr::null_mut(), origin.x, origin.y, w, h, SWP_NOZORDER | SWP_NOACTIVATE);
        if IsWindowVisible(owner) != 0 && IsIconic(owner) == 0 && IsWindowVisible(hwnd) == 0 {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        }
    }
    mask();
}

fn show() {
    tip::hide();
    mask();
    unsafe {
        if shell::shy() {
            ShowWindow(window(), SW_SHOWNOACTIVATE);
        } else {
            ShowWindow(window(), SW_SHOW);
            SetFocus(window());
        }
    }
}

pub fn open_with(text: &str) {
    begin(text, false);
}

pub fn open_address() {
    if bar_open() && !finding() {
        return close();
    }
    let url = shell::address();
    begin(&url, !url.is_empty());
}

pub fn panel_open(kind: panel::Kind) {
    place();
    panel::open(kind);
    let held = HOLD.get();
    if finding() {
        shell::stop_find(false);
    }
    paint::edit(|s| {
        s.sheet = kind == panel::Kind::Settings || (!matches!(kind, panel::Kind::Vault) && shell::settings_active());
        s.bar.set(false);
        if !held {
            s.shore.set(false);
        }
        s.menu.set(true);
    });
    panel::draw();
    show();
}

pub fn close_quiet() {
    panel::clear();
    paint::edit(|s| {
        s.menu.set(false);
    });
}

pub fn tick() {
    if panel::active() && is_open() {
        panel::draw();
    }
}

fn begin(text: &str, chosen: bool) {
    panel::clear();
    if store::setting("hint_used").is_none() {
        store::set_setting("hint_used", serde_json::json!(true));
        strip::refresh();
    }
    crate::engine::ctx_drop();
    place();
    if finding() {
        shell::stop_find(false);
    }
    paint::edit(|s| {
        s.sheet = false;
        s.menu.set(false);
        s.shore.set(false);
        s.bar.set(true);
        s.find = false;
        s.text = text.to_string();
        s.caret = text.len();
        s.mark = None;
        s.chosen = chosen;
    });
    bar::suggest();
    show();
}

pub fn close() {
    if finding() {
        shell::stop_find(true);
    }
    unsafe {
        if GetCapture() == window() {
            ReleaseCapture();
        }
    }
    if bar::dragging() {
        bar::lift();
    }
    crate::engine::ctx_drop();
    panel::clear();
    let keep = HOLD.replace(false) && over_rail();
    let was = paint::edit(|s| {
        let bar = s.bar.set(false);
        let menu = s.menu.set(false);
        if !keep {
            s.shore.set(false);
        }
        bar || menu
    });
    if was == Some(true) {
        shell::focus_page();
    }
    shell::sync_sheet();
}

fn settle(outcome: Outcome) {
    match outcome {
        Outcome::Stay => {}
        Outcome::Close => close(),
        Outcome::Run(cmd) => {
            close();
            cmd::run(cmd);
        }
    }
}

pub fn menu_at(at: [f32; 2], right: bool, width: f32, items: Vec<Item>) {
    if items.is_empty() {
        return;
    }
    panel::clear();
    crate::engine::ctx_drop();
    MENU.with(|m| {
        let mut m = m.borrow_mut();
        m.items = items;
        m.hover = None;
        m.at = at;
        m.right = right;
        m.width = width;
    });
    place();
    let held = HOLD.get();
    let sheet = shell::settings_active();
    if finding() {
        shell::stop_find(false);
    }
    paint::edit(|s| {
        s.sheet = sheet;
        s.bar.set(false);
        if !held {
            s.shore.set(false);
        }
        s.menu.set(true);
    });
    draw_menu();
    show();
}

fn draw_menu() {
    let Some((size, k)) = paint::edit(|s| (s.over_size, s.scale)) else {
        return;
    };
    let sheet = shell::settings_active();
    let mut scene = if sheet { panel::under() } else { Scene::default() };
    let (texts, images) = (scene.labels.len(), scene.pictures.len());
    let stage = shell::stage();
    let mut zones = Vec::new();
    let spot = MENU.with(|m| {
        let m = m.borrow();
        let width = m.width * k;
        let row = 32.0 * k;
        let pad = 7.0 * k;
        let rules = m.items.iter().filter(|r| r.rule).count() as f32;
        let height = pad * 2.0 + row * m.items.len() as f32 + rules * 13.0 * k;
        let (mut low, mut high) = if sheet { (stage[0] + 6.0 * k, stage[0] + stage[2] - width - 6.0 * k) } else { (6.0 * k, size.0 as f32 - width - 6.0 * k) };
        if HOLD.get() && shore_shown() {
            let rail = strip::rail_width(k, true) + 10.0 * k;
            if strip::side() == Side::Right {
                high = high.min(size.0 as f32 - rail - width);
            } else {
                low = low.max(rail);
            }
        }
        let roof = if sheet { stage[1] + 6.0 * k } else { 6.0 * k };
        let x = (if m.right { m.at[0] - width } else { m.at[0] }).clamp(low, high.max(low));
        let y = m.at[1].clamp(roof, (size.1 as f32 - height - 6.0 * k).max(roof));
        scene.quads.push(Quad {
            rect: [x + 6.0 * k, y + 16.0 * k, width - 12.0 * k, height - 8.0 * k],
            fill: [0.0, 0.0, 0.0, 0.62],
            radius: 16.0 * k,
            soft: 30.0 * k,
            ..Default::default()
        });
        scene.quads.push(Quad {
            rect: [x, y, width, height],
            fill: tone(RAISED, 0.985),
            line: white(0.12),
            radius: 16.0 * k,
            border: 1.0,
            ..Default::default()
        });
        let icons = m.items.iter().any(|r| r.icon != 0);
        let mut top = y + pad;
        for (i, r) in m.items.iter().enumerate() {
            if r.rule {
                scene.quads.push(Quad {
                    rect: [x + 16.0 * k, top + 6.0 * k, width - 32.0 * k, 1.0],
                    fill: white(0.09),
                    ..Default::default()
                });
                top += 13.0 * k;
            }
            let rect = [x + pad, top, width - pad * 2.0, row];
            let live = !matches!(r.cmd, Cmd::Idle);
            if live && m.hover == Some(i) {
                scene.quads.push(Quad { rect, fill: white(0.12), radius: 10.0 * k, ..Default::default() });
            }
            let mid = top + row / 2.0;
            let mut left = rect[0] + 11.0 * k;
            if icons {
                if r.icon != 0 && paint::has_icon(r.icon) {
                    let s = (16.0 * k).round();
                    scene.pictures.push(Picture { key: r.icon, rect: [left.round(), (mid - s / 2.0).round(), s, s], slot: 0, side: 0, ..Default::default() });
                } else if r.icon != 0 {
                    strip::ico(&mut scene, "globe", left + 8.0 * k, mid, 16.0 * k, DIM, 0, 0);
                }
                left += 26.0 * k;
            }
            let note = if r.note.is_empty() { 0.0 } else { (r.note.chars().count() as f32 * 7.4 + 14.0) * k };
            scene.labels.push(Label {
                text: r.text.clone(),
                x: left,
                y: mid,
                size: 13.5 * k,
                color: if live || !r.note.is_empty() { INK } else { DIM },
                width: rect[0] + rect[2] - left - note - 10.0 * k,
                bold: !live && r.note.is_empty() && icons,
                ..Default::default()
            });
            if note > 0.0 {
                scene.labels.push(Label {
                    text: r.note.clone(),
                    x: rect[0] + rect[2] - note,
                    y: mid,
                    size: 11.5 * k,
                    color: FAINT,
                    width: note,
                    face: 2,
                    ..Default::default()
                });
            }
            zones.push(rect);
            top += row;
        }
        [x, y, width, height]
    });
    if sheet {
        let inside = |x0: f32, y0: f32, x1: f32, y1: f32| x1 > spot[0] && x0 < spot[0] + spot[2] && y1 > spot[1] && y0 < spot[1] + spot[3];
        let mut at = 0;
        scene.labels.retain(|label| {
            at += 1;
            if at > texts {
                return true;
            }
            let wide = (strip::est(&label.text, label.size) * 1.15 + strip::est(&label.rest, label.size)).min(label.width.max(1.0));
            let left = match label.side {
                3 => label.x - wide / 2.0,
                4 => label.x - wide,
                _ => label.x,
            };
            !inside(left, label.y - label.size * 0.7, left + wide, label.y + label.size * 0.7)
        });
        let mut at = 0;
        scene.pictures.retain(|picture| {
            at += 1;
            at > images || !inside(picture.rect[0], picture.rect[1], picture.rect[0] + picture.rect[2], picture.rect[1] + picture.rect[3])
        });
    }
    MENU.with(|m| m.borrow_mut().zones = zones);
    paint::edit(|s| {
        s.menu_scene = scene;
        s.menu_dirty = true;
    });
}

pub fn shore_open() {
    if shore_shown() || (is_open() && !panel::settings_open()) || bar_open() || strip::side() == Side::Row || strip::kept() {
        return;
    }
    place();
    paint::edit(|s| {
        s.shore.set(true);
    });
    SHORE.with(|s| {
        let mut s = s.borrow_mut();
        s.hover = None;
        s.leaving = false;
    });
    draw_shore();
    tip::hide();
    mask();
}

fn shore_close() {
    if HOLD.get() {
        return;
    }
    paint::edit(|s| {
        s.shore.set(false);
    });
}

pub fn rail_gap(k: f32) -> f32 {
    if HOLD.get() && shore_shown() { strip::rail_width(k, true) - strip::rail_width(k, false) + 6.0 * k } else { 0.0 }
}

fn over_rail() -> bool {
    let hwnd = window();
    let mut at = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut at);
        ScreenToClient(hwnd, &mut at);
    }
    let (wide, k) = paint::edit(|s| (s.over_size.0 as f32, s.scale)).unwrap_or((0.0, 1.0));
    let reach = strip::rail_width(k, true) + 30.0 * k;
    let (x, y) = (at.x as f32, at.y as f32);
    y >= shell::stage()[1] - 2.0 * k && if strip::side() == Side::Right { x >= wide - reach && x <= wide } else { x >= 0.0 && x <= reach }
}

fn hold(open: impl FnOnce()) {
    HOLD.set(true);
    open();
    if !is_open() || panel::settings_open() {
        HOLD.set(false);
    }
    if !is_open() {
        shore_close();
    } else if shore_shown() {
        draw_shore();
    }
}

fn draw_shore() {
    let Some((size, k)) = paint::edit(|s| (s.over_size, s.scale)) else {
        return;
    };
    let Some(view) = shell::view() else {
        return;
    };
    let right = strip::side() == Side::Right;
    let top = shell::stage()[1];
    let (w, h) = (size.0 as f32, size.1 as f32);
    let wide = strip::rail_width(k, true);
    let x0 = if right { w - wide } else { 0.0 };
    let mut scene = Scene::default();
    if panel::settings_open() {
        scene.quads.push(Quad {
            rect: [if right { x0 - 6.0 * k } else { -40.0 * k }, top, wide + 46.0 * k, h - top],
            fill: [0.03, 0.042, 0.062, 0.94],
            soft: 14.0 * k,
            ..Default::default()
        });
    }
    let hover = SHORE.with(|s| s.borrow().hover);
    let mut zones = Vec::new();
    strip::rail_scene(&view, x0, top, h, true, right, hover, &strip::folds(), &mut scene, &mut zones);
    SHORE.with(|s| s.borrow_mut().zones = zones);
    paint::edit(|s| {
        s.shore_scene = scene;
        s.shore_dirty = true;
    });
}

fn shore_at(lparam: LPARAM) -> Option<RailHit> {
    let (x, y) = point(lparam);
    SHORE.with(|s| s.borrow().zones.iter().find(|z| x >= z.rect[0] && x < z.rect[0] + z.rect[2] && y >= z.rect[1] && y < z.rect[1] + z.rect[3]).map(|z| z.hit))
}

fn point(lparam: LPARAM) -> (f32, f32) {
    ((lparam & 0xFFFF) as i16 as f32, ((lparam >> 16) & 0xFFFF) as i16 as f32)
}

pub fn char_of(wparam: WPARAM) -> Option<char> {
    match wparam {
        0xD800..=0xDBFF => {
            HIGH.set(wparam as u16);
            None
        }
        0xDC00..=0xDFFF => char::decode_utf16([HIGH.replace(0), wparam as u16]).next()?.ok(),
        _ => {
            HIGH.set(0);
            char::from_u32(wparam as u32)
        }
    }
}

fn row_at(lparam: LPARAM) -> Option<usize> {
    let (x, y) = point(lparam);
    MENU.with(|m| m.borrow().zones.iter().position(|r| x >= r[0] && x < r[0] + r[2] && y >= r[1] && y < r[1] + r[3]))
}

fn hover(next: Option<usize>) {
    let changed = MENU.with(|m| {
        let mut m = m.borrow_mut();
        let changed = m.hover != next;
        m.hover = next;
        changed
    });
    if changed {
        draw_menu();
    }
}

fn pick(index: Option<usize>) {
    let chosen = index.and_then(|i| MENU.with(|m| m.borrow().items.get(i).map(|r| r.cmd.clone())));
    match chosen {
        Some(Cmd::Idle) => {}
        Some(Cmd::Context(id)) => {
            let cb = crate::engine::ctx_take();
            close();
            crate::engine::ctx_fire(cb, id);
        }
        Some(cmd) => {
            close();
            cmd::run(cmd);
        }
        None => close(),
    }
}

fn step(by: i32) {
    let next = MENU.with(|m| {
        let m = m.borrow();
        let n = m.items.len() as i32;
        let mut i = m.hover.map(|h| h as i32).unwrap_or(if by > 0 { -1 } else { n });
        for _ in 0..n {
            i = (i + by).rem_euclid(n);
            if !matches!(m.items[i as usize].cmd, Cmd::Idle) {
                return Some(i as usize);
            }
        }
        None
    });
    hover(next);
}

unsafe extern "system" fn wnd_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let _scope = shell::enter(unsafe { GetWindow(hwnd, GW_OWNER) });
    let bar = bar_open();
    let shore = !bar && shore_shown() && (!is_open() || panel::settings_open());
    let menu = !bar && !shore && is_open();
    let sheet = menu && panel::active();
    match msg {
        WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN if intro_on() => {
            intro_skip();
            0
        }
        WM_NCHITTEST if intro_on() => HTCLIENT as LRESULT,
        WM_MOUSEMOVE if sheet => {
            let (x, y) = point(lparam);
            panel::hover(x, y);
            0
        }
        WM_LBUTTONDOWN if sheet => {
            let (x, y) = point(lparam);
            if panel::press(x, y) {
                if panel::dragging() {
                    unsafe { SetCapture(hwnd) };
                }
            } else if panel::settings_open() && shell::settings_active() {
                shell::close(shell::active());
            } else {
                close();
            }
            0
        }
        WM_LBUTTONUP if sheet => {
            if panel::dragging() {
                unsafe { ReleaseCapture() };
            }
            panel::release();
            0
        }
        WM_KEYDOWN | WM_SYSKEYDOWN if sheet && !(msg == WM_SYSKEYDOWN && wparam == 0x73) => {
            let down = |key: i32| unsafe { GetKeyState(key) } < 0;
            if !panel::key(wparam as i32, down(0x11), down(0x10), down(0x12)) {
                if panel::settings_open() && shell::settings_active() {
                    cmd::hotkey(wparam as i32, down(0x11), down(0x10), down(0x12));
                } else if wparam == 0x1B {
                    close();
                }
            }
            0
        }
        WM_CHAR if sheet => {
            if let Some(c) = char_of(wparam).filter(|c| !c.is_control()) {
                panel::typed(c);
            }
            0
        }
        WM_SYSCHAR if sheet => 0,
        WM_MOUSEWHEEL if shore && !sheet => {
            let delta = ((wparam >> 16) & 0xFFFF) as i16 as i32;
            if strip::rail_scroll(-(delta / 120).signum() * 3 * (delta.abs() / 120).max(1)) {
                draw_shore();
            }
            0
        }
        WM_MOUSEWHEEL if sheet => {
            panel::wheel(((wparam >> 16) & 0xFFFF) as i16 as f32);
            0
        }
        WM_TIMER => {
            unsafe { KillTimer(hwnd, wparam) };
            if wparam == 24 {
                shell::switch_pending();
                return 0;
            }
            if wparam == 25 {
                intro_tick();
                return 0;
            }
            if wparam == 23 {
                if SHORE.with(|s| std::mem::replace(&mut s.borrow_mut().leaving, false)) {
                    shore_close();
                }
                return 0;
            }
            if wparam == 21 && offering(hwnd) {
                drop_offer();
            }
            paint::edit(|s| {
                if wparam == 21 {
                    s.toast.set(false);
                } else if wparam == 22 {
                    s.veil.set(false);
                }
            });
            0
        }
        WM_NCHITTEST if (!bar || finding()) && !menu && !shore => {
            let mut at = POINT { x: (lparam & 0xFFFF) as i16 as i32, y: ((lparam >> 16) & 0xFFFF) as i16 as i32 };
            unsafe { ScreenToClient(hwnd, &mut at) };
            let r = if bar { find_rect() } else { paint::edit(|s| s.rest_rect) }.unwrap_or([0; 4]);
            if offered(at.x, at.y) || (r[2] > 0 && at.x >= r[0] && at.x < r[0] + r[2] && at.y >= r[1] && at.y < r[1] + r[3]) { HTCLIENT as LRESULT } else { HTTRANSPARENT as LRESULT }
        }
        WM_MOUSEACTIVATE if (!bar || (finding() && over_offer())) && !menu => MA_NOACTIVATE as LRESULT,
        WM_LBUTTONDOWN if !bar && !menu && !shore => {
            let (x, y) = point(lparam);
            if offered(x as i32, y as i32) {
                run_offer();
            } else {
                open_address();
            }
            0
        }
        WM_MOUSEMOVE if shore => {
            let mut track = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: TME_LEAVE, hwndTrack: hwnd, dwHoverTime: 0 };
            unsafe { TrackMouseEvent(&mut track) };
            let k = paint::edit(|s| s.scale).unwrap_or(1.0);
            let (px, py) = point(lparam);
            let wide = paint::edit(|s| s.over_size.0).unwrap_or(0) as f32;
            let reach = strip::rail_width(k, true) + 30.0 * k;
            let away = if strip::side() == Side::Right { px < wide - reach } else { px > reach };
            if away || py < shell::stage()[1] - 2.0 * k {
                if !SHORE.with(|s| std::mem::replace(&mut s.borrow_mut().leaving, true)) {
                    unsafe { SetTimer(hwnd, 23, 240, None) };
                }
                if SHORE.with(|s| s.borrow_mut().hover.take()).is_some() {
                    draw_shore();
                }
            } else {
                if SHORE.with(|s| std::mem::replace(&mut s.borrow_mut().leaving, false)) {
                    unsafe { KillTimer(hwnd, 23) };
                }
                let next = shore_at(lparam);
                if SHORE.with(|s| std::mem::replace(&mut s.borrow_mut().hover, next)) != next {
                    draw_shore();
                }
            }
            0
        }
        WM_MOUSELEAVE if shore => {
            if SHORE.with(|s| s.borrow_mut().hover.take()).is_some() {
                draw_shore();
            }
            if !SHORE.with(|s| std::mem::replace(&mut s.borrow_mut().leaving, true)) {
                unsafe { SetTimer(hwnd, 23, 240, None) };
            }
            0
        }
        WM_LBUTTONDOWN | WM_MBUTTONDOWN | WM_RBUTTONDOWN if shore => {
            let (x, y) = point(lparam);
            let right = strip::side() == Side::Right;
            match shore_at(lparam) {
                Some(RailHit::Mark(i)) if msg == WM_RBUTTONDOWN => {
                    hold(|| menu_at([x, y + 8.0], right, 240.0, cmd::mark_items(i)));
                }
                Some(RailHit::Space(i)) | Some(RailHit::EditSpace(i)) if msg == WM_RBUTTONDOWN => {
                    hold(|| menu_at([x, y + 8.0], right, 270.0, cmd::space_items(i)));
                }
                Some(RailHit::Mark(i)) if store::marks().get(i).is_some_and(|m| m.url.is_empty()) => {
                    strip::fold(i);
                    draw_shore();
                }
                Some(RailHit::Mark(i)) if msg == WM_MBUTTONDOWN => {
                    shore_close();
                    if let Some(mark) = store::marks().get(i) {
                        cmd::run(Cmd::OpenNew(mark.url.clone()));
                    }
                }
                Some(RailHit::Kid(i, j)) if msg == WM_MBUTTONDOWN => {
                    shore_close();
                    if let Some(kid) = store::marks().get(i).and_then(|m| m.kids.get(j).cloned()) {
                        cmd::run(Cmd::OpenNew(kid.url));
                    }
                }
                Some(hit) if msg == WM_LBUTTONDOWN => {
                    hold(|| strip::rail_act(hit));
                }
                _ => shore_close(),
            }
            0
        }
        WM_CHAR if bar => {
            if let Some(c) = char_of(wparam).filter(|c| !c.is_control()) {
                bar::typed(c);
            }
            0
        }
        WM_KEYDOWN if bar => {
            settle(bar::key(wparam, hwnd));
            0
        }
        WM_MOUSEMOVE if bar => {
            let (x, y) = point(lparam);
            if bar::dragging() && wparam & 1 != 0 {
                bar::drag(x);
            } else {
                bar::hover(x, y);
            }
            0
        }
        WM_LBUTTONDOWN if bar => {
            let (x, y) = point(lparam);
            if finding() && offered(x as i32, y as i32) {
                run_offer();
                return 0;
            }
            settle(bar::click(x, y));
            if bar::dragging() {
                unsafe { SetCapture(hwnd) };
            }
            0
        }
        WM_LBUTTONUP if bar => {
            if bar::dragging() {
                unsafe { ReleaseCapture() };
            }
            bar::lift();
            0
        }
        WM_KEYDOWN if menu => {
            match wparam {
                0x1B => close(),
                0x26 => step(-1),
                0x28 => step(1),
                0x0D => pick(MENU.with(|m| m.borrow().hover)),
                _ => {}
            }
            0
        }
        WM_MOUSEMOVE if menu => {
            hover(row_at(lparam));
            0
        }
        WM_LBUTTONDOWN if menu => {
            pick(row_at(lparam));
            0
        }
        WM_RBUTTONDOWN | WM_MBUTTONDOWN if menu => {
            close();
            0
        }
        WM_ACTIVATE if wparam & 0xFFFF != 0 && !bar && !menu => {
            let r = unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
            shell::sync_sheet();
            r
        }
        WM_KILLFOCUS => {
            let tab = panel::settings_open() && shell::settings_active();
            if (bar || menu) && !tab && !finding() && wparam as HWND != hwnd && !(cfg!(debug_assertions) && std::env::var_os("NISLI_HOLD").is_some()) {
                close();
            }
            0
        }
        DONE => {
            mask();
            0
        }
        WM_ERASEBKGND => 1,
        WM_CLOSE => {
            unsafe { PostMessageW(GetWindow(hwnd, GW_OWNER), WM_CLOSE, 0, 0) };
            0
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}
