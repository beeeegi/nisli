use crate::overlay::{self, Item};
use crate::{block, paint, panel, shell, store, strip};
use serde_json::{Value, json};

#[derive(Clone)]
pub enum Cmd {
    Idle,
    NewTab,
    NewWindow,
    Private,
    MoveOut(usize),
    Open(String),
    OpenNew(String),
    Popup(String),
    Activate(usize),
    Close(usize),
    CloseOthers(usize),
    CloseRight(usize),
    Reload(usize),
    Duplicate(usize),
    Pin(usize),
    Mute(usize),
    CloseActive,
    Reopen,
    ReloadActive,
    PinActive,
    MuteActive,
    DuplicateActive,
    Back,
    Forward,
    Step(i32),
    Bar,
    Address,
    Bookmark,
    Unmark(usize),
    Folder(usize),
    Split,
    SplitWith(usize),
    Other,
    Narrow,
    Widen,
    Space(usize),
    NewSpace(String),
    AskSpace,
    DropSpace(usize),
    Themes,
    Theme(String),
    Limits,
    Settings,
    SleepOthers,
    Extensions,
    Keys,
    Shield,
    Screenshot,
    DefaultBrowser,
    Rewind,
    RewindClear,
    Fill,
    SavePass,
    PinMarks,
    ShieldSite,
    EditSpace(usize),
    MoreMarks(usize),
    MoveTab(usize, usize),
    MoveSpace(usize, i32),
    SleepSpace(usize),
    Rail(&'static str),
    Spaces,
    SaveOffer,
    AllowNotify,
    TileHide(String),
    TileShift(String, i32),
    Marks,
    MoveMark(usize, i32),
    NotifySite,
    Copy(String),
    Zoom(i32),
    OpenBack(String),
    OpenWindow(String, bool),
    Context(i32),
    Find,
    DevTools,
    DevPick,
    Inspect(i32, i32),
    Update,
    CheckUpdate,
    History,
    Downloads,
    OpenDownload(u32),
}

pub struct Action {
    pub id: &'static str,
    pub name: &'static str,
    pub keys: &'static str,
}

pub const ACTIONS: &[Action] = &[
    Action { id: "bar", name: "Command bar", keys: "Ctrl+K" },
    Action { id: "address", name: "Edit the address", keys: "Ctrl+L" },
    Action { id: "newtab", name: "New tab", keys: "Ctrl+T" },
    Action { id: "newwin", name: "New window", keys: "Ctrl+N" },
    Action { id: "private", name: "Private window", keys: "Ctrl+Shift+N" },
    Action { id: "close", name: "Close tab", keys: "Ctrl+W" },
    Action { id: "reopen", name: "Reopen closed tab", keys: "Ctrl+Shift+T" },
    Action { id: "next", name: "Next tab", keys: "Ctrl+Tab" },
    Action { id: "prev", name: "Previous tab", keys: "Ctrl+Shift+Tab" },
    Action { id: "tab", name: "Go to tab", keys: "Ctrl+Digit" },
    Action { id: "ws", name: "Switch workspace", keys: "Alt+Digit" },
    Action { id: "split", name: "Split view", keys: "Alt+S" },
    Action { id: "other", name: "Focus the other pane", keys: "Alt+O" },
    Action { id: "narrow", name: "Shrink the left pane", keys: "Alt+[" },
    Action { id: "widen", name: "Grow the left pane", keys: "Alt+]" },
    Action { id: "shore", name: "Keep the rail open", keys: "Alt+M" },
    Action { id: "pin", name: "Pin tab", keys: "Alt+P" },
    Action { id: "reload", name: "Reload page", keys: "Ctrl+R" },
    Action { id: "sleep", name: "Sleep other tabs", keys: "Alt+Z" },
    Action { id: "fill", name: "Fill password", keys: "Ctrl+Shift+L" },
    Action { id: "savepass", name: "Save password", keys: "Alt+Shift+L" },
    Action { id: "limits", name: "Limits panel", keys: "Alt+G" },
    Action { id: "exts", name: "Extensions", keys: "Alt+X" },
    Action { id: "settings", name: "Settings", keys: "Ctrl+," },
    Action { id: "mark", name: "Bookmark this page", keys: "Ctrl+D" },
    Action { id: "find", name: "Find on page", keys: "Ctrl+F" },
    Action { id: "history", name: "History", keys: "Ctrl+H" },
    Action { id: "downloads", name: "Downloads", keys: "Ctrl+J" },
    Action { id: "devtools", name: "Developer tools", keys: "Ctrl+Shift+I" },
    Action { id: "picker", name: "Pick an element to inspect", keys: "Ctrl+Shift+C" },
    Action { id: "back", name: "Back", keys: "Alt+Left" },
    Action { id: "fwd", name: "Forward", keys: "Alt+Right" },
];

fn cmd_of(id: &str, digit: usize) -> Cmd {
    match id {
        "bar" => Cmd::Bar,
        "devtools" => Cmd::DevTools,
        "picker" => Cmd::DevPick,
        "address" => Cmd::Address,
        "newtab" => Cmd::NewTab,
        "newwin" => Cmd::NewWindow,
        "private" => Cmd::Private,
        "close" => Cmd::CloseActive,
        "reopen" => Cmd::Reopen,
        "next" => Cmd::Step(1),
        "prev" => Cmd::Step(-1),
        "tab" => Cmd::Activate(digit),
        "ws" => Cmd::Space(digit),
        "split" => Cmd::Split,
        "other" => Cmd::Other,
        "narrow" => Cmd::Narrow,
        "widen" => Cmd::Widen,
        "shore" => Cmd::PinMarks,
        "pin" => Cmd::PinActive,
        "reload" => Cmd::ReloadActive,
        "sleep" => Cmd::SleepOthers,
        "fill" => Cmd::Fill,
        "savepass" => Cmd::SavePass,
        "limits" => Cmd::Limits,
        "exts" => Cmd::Extensions,
        "settings" => Cmd::Settings,
        "mark" => Cmd::Bookmark,
        "find" => Cmd::Find,
        "history" => Cmd::History,
        "downloads" => Cmd::Downloads,
        "back" => Cmd::Back,
        "fwd" => Cmd::Forward,
        _ => Cmd::Idle,
    }
}

pub fn bound(id: &str) -> String {
    if let Some(combo) = store::setting("keys").and_then(|k| k.get(id).and_then(Value::as_str).map(str::to_string)) {
        return combo;
    }
    ACTIONS.iter().find(|a| a.id == id).map(|a| a.keys.to_string()).unwrap_or_default()
}

pub fn enabled(id: &str) -> bool {
    !store::setting("keys_off").and_then(|v| v.as_array().map(|list| list.iter().any(|x| x.as_str() == Some(id)))).unwrap_or(false)
}

pub fn show(combo: &str) -> String {
    combo
        .split('+')
        .map(|part| match part {
            "Digit" => "1 \u{2026} 9",
            "Left" => "\u{2190}",
            "Right" => "\u{2192}",
            "Up" => "\u{2191}",
            "Down" => "\u{2193}",
            other => other,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn keys(id: &str) -> String {
    if enabled(id) { show(&bound(id)) } else { String::new() }
}

fn slot(combo: &str) -> String {
    match combo.rsplit_once('+') {
        Some((held, key)) if matches!(key.as_bytes(), [b'1'..=b'9']) => format!("{held}+Digit"),
        _ => combo.to_string(),
    }
}

pub fn rebind(id: &str, combo: &str) -> Option<&'static str> {
    let mut map = store::setting("keys").and_then(|v| v.as_object().cloned()).unwrap_or_default();
    let mut lost = None;
    if !combo.is_empty() {
        for action in ACTIONS {
            let have = bound(action.id);
            if action.id != id && (have == combo || slot(&have) == combo || have == slot(combo)) {
                map.insert(action.id.to_string(), json!(""));
                lost = Some(action.name);
            }
        }
    }
    map.insert(id.to_string(), json!(combo));
    store::set_setting("keys", Value::Object(map));
    lost
}

pub fn switch_key(id: &str) {
    let mut off: Vec<String> = store::setting("keys_off")
        .and_then(|v| v.as_array().map(|list| list.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()))
        .unwrap_or_default();
    match off.iter().position(|x| x == id) {
        Some(at) => {
            off.remove(at);
        }
        None => off.push(id.to_string()),
    }
    store::set_setting("keys_off", json!(off));
}

pub fn reset_keys() {
    store::set_setting("keys", json!({}));
    store::set_setting("keys_off", json!([]));
}

pub fn key_name(code: i32) -> Option<String> {
    let name = match code {
        0x30..=0x39 | 0x41..=0x5A => return Some((code as u8 as char).to_string()),
        0x70..=0x7B => return Some(format!("F{}", code - 0x6F)),
        0x09 => "Tab",
        0x0D => "Enter",
        0x20 => "Space",
        0x21 => "PageUp",
        0x22 => "PageDown",
        0x23 => "End",
        0x24 => "Home",
        0x25 => "Left",
        0x26 => "Up",
        0x27 => "Right",
        0x28 => "Down",
        0xBA => ";",
        0xBB => "=",
        0xBC => ",",
        0xBD => "-",
        0xBE => ".",
        0xBF => "/",
        0xC0 => "`",
        0xDB => "[",
        0xDC => "\\",
        0xDD => "]",
        0xDE => "'",
        _ => return None,
    };
    Some(name.to_string())
}

pub fn mods(ctrl: bool, shift: bool, alt: bool) -> String {
    format!("{}{}{}", if ctrl { "Ctrl+" } else { "" }, if alt { "Alt+" } else { "" }, if shift { "Shift+" } else { "" })
}

pub fn commands() -> Vec<(&'static str, String, &'static str, Cmd)> {
    let k = |id: &str| keys(id);
    vec![
        ("New tab", k("newtab"), "new tab open", Cmd::NewTab),
        ("New window", k("newwin"), "new window open", Cmd::NewWindow),
        ("Private window", k("private"), "private window incognito secret", Cmd::Private),
        ("Move tab to a new window", String::new(), "move tab new window separate detach tear", Cmd::MoveOut(usize::MAX)),
        ("Close tab", k("close"), "close tab", Cmd::CloseActive),
        ("Reopen closed tab", k("reopen"), "reopen restore undo closed tab", Cmd::Reopen),
        ("Reload page", k("reload"), "reload refresh", Cmd::ReloadActive),
        ("Back", k("back"), "back previous page", Cmd::Back),
        ("Forward", k("fwd"), "forward next page", Cmd::Forward),
        ("Pin or unpin tab", k("pin"), "pin unpin tab", Cmd::PinActive),
        ("Mute or unmute tab", String::new(), "mute unmute sound audio", Cmd::MuteActive),
        ("Duplicate tab", String::new(), "duplicate copy tab", Cmd::DuplicateActive),
        ("Bookmark this page", k("mark"), "bookmark save star favourite favorite", Cmd::Bookmark),
        ("Extensions", k("exts"), "extensions addons plugins", Cmd::Extensions),
        ("Manage extensions", String::new(), "manage extensions addons settings", Cmd::OpenNew("chrome://extensions/".into())),
        ("Get more extensions", String::new(), "store web store extensions install", Cmd::OpenNew("https://chromewebstore.google.com/category/extensions".into())),
        ("History", k("history"), "history visited", Cmd::History),
        ("Check for updates", String::new(), "update upgrade version new", Cmd::CheckUpdate),
        ("Find on page", k("find"), "find search page text", Cmd::Find),
        ("Downloads", k("downloads"), "downloads files", Cmd::Downloads),
        ("Settings", k("settings"), "settings options preferences config look", Cmd::Settings),
        ("Keyboard shortcuts", String::new(), "keyboard shortcuts keybinds keys hotkeys help hints rebind", Cmd::Keys),
        ("Rewind: turn on or off", String::new(), "rewind recall remember memory search everything pages read full text", Cmd::Rewind),
        ("Rewind: forget everything", String::new(), "rewind recall clear delete forget wipe memory", Cmd::RewindClear),
        ("Make Nisli the default browser", String::new(), "default browser set links open windows apps", Cmd::DefaultBrowser),
        ("Screenshot this page", String::new(), "screenshot screen capture picture image save png", Cmd::Screenshot),
        ("Turn ad blocking on or off", String::new(), "ad block adblock ads tracker shield privacy", Cmd::Shield),
        ("Ad blocking on or off for this site", String::new(), "ad block adblock this site allow whitelist shield", Cmd::ShieldSite),
        ("Sleep other tabs", k("sleep"), "sleep other tabs memory free", Cmd::SleepOthers),
        ("New workspace", String::new(), "new workspace space group", Cmd::AskSpace),
        ("Split view", k("split"), "split view side by side two pages", Cmd::Split),
        ("Keep the rail open or fold it", k("shore"), "rail bookmarks workspaces visible pinned panel sidebar keep open fold", Cmd::PinMarks),
        ("Move the rail: on the right", String::new(), "rail right side bookmarks workspaces layout", Cmd::Rail("right")),
        ("Move the rail: on the left", String::new(), "rail left side bookmarks workspaces layout", Cmd::Rail("left")),
        ("Move the rail: as a third row", String::new(), "rail third row top bookmarks bar workspaces layout", Cmd::Rail("row")),
        ("Manage workspaces", String::new(), "manage workspaces spaces edit rename delete icons", Cmd::Spaces),
        ("Focus the other pane", k("other"), "focus other pane split", Cmd::Other),
        ("Limits", k("limits"), "memory limit ram limits processor network speed", Cmd::Limits),
        ("Fill password", k("fill"), "fill password vault sign in login pin", Cmd::Fill),
        ("Save password", k("savepass"), "save password vault remember login pin", Cmd::SavePass),
        ("Theme: Dusk", String::new(), "theme dusk colour color look", Cmd::Theme("Dusk".into())),
        ("Theme: Ember", String::new(), "theme ember colour color look", Cmd::Theme("Ember".into())),
        ("Theme: Moss", String::new(), "theme moss colour color look", Cmd::Theme("Moss".into())),
        ("Theme: Orchid", String::new(), "theme orchid colour color look", Cmd::Theme("Orchid".into())),
        ("Theme: Crimson", String::new(), "theme crimson colour color look", Cmd::Theme("Crimson".into())),
        ("Theme: Abyss", String::new(), "theme abyss colour color look", Cmd::Theme("Abyss".into())),
        ("Theme: Ash", String::new(), "theme ash colour color look", Cmd::Theme("Ash".into())),
    ]
}

pub fn run(cmd: Cmd) {
    match cmd {
        Cmd::Idle => {}
        Cmd::NewTab => shell::new_tab(),
        Cmd::NewWindow => shell::new_window(),
        Cmd::Private => shell::new_private(),
        Cmd::MoveOut(i) => shell::move_out(if i == usize::MAX { shell::active() } else { i }),
        Cmd::Open(url) => shell::navigate(&url),
        Cmd::OpenNew(url) => shell::open(&url),
        Cmd::OpenBack(url) => shell::open_back(&url),
        Cmd::OpenWindow(url, private) => shell::open_window(&url, private),
        Cmd::DevTools => crate::devtools::toggle(),
        Cmd::DevPick => crate::devtools::pick(),
        Cmd::Inspect(x, y) => crate::devtools::inspect_at(x, y),
        Cmd::Context(id) => crate::engine::ctx_fire(crate::engine::ctx_take(), id),
        Cmd::Find => overlay::open_find(),
        Cmd::Update => crate::update::apply(),
        Cmd::CheckUpdate => crate::update::check(true),
        Cmd::Popup(url) => shell::popup(&url),
        Cmd::Activate(i) => shell::activate(i),
        Cmd::Close(i) => shell::close(i),
        Cmd::CloseOthers(i) => shell::close_others(i),
        Cmd::CloseRight(i) => shell::close_right(i),
        Cmd::Reload(i) => shell::reload_now(Some(i)),
        Cmd::Duplicate(i) => shell::duplicate(i),
        Cmd::Pin(i) => shell::pin(i),
        Cmd::Mute(i) => shell::mute(i),
        Cmd::CloseActive => {
            if shell::flags(shell::active()).0 {
                overlay::toast("Pinned tabs stay open. Unpin it first");
            } else {
                shell::close(shell::active());
            }
        }
        Cmd::Reopen => shell::reopen(),
        Cmd::ReloadActive => shell::reload_now(None),
        Cmd::PinActive => shell::pin(shell::active()),
        Cmd::MuteActive => shell::mute(shell::active()),
        Cmd::DuplicateActive => shell::duplicate(shell::active()),
        Cmd::Back => shell::travel(-1),
        Cmd::Forward => shell::travel(1),
        Cmd::Step(by) => shell::step(by),
        Cmd::Bar => overlay::open_with(""),
        Cmd::Address => overlay::open_address(),
        Cmd::Bookmark => shell::bookmark(),
        Cmd::Unmark(i) => {
            store::remove_mark(i);
            shell::refresh_all();
        }
        Cmd::Folder(i) => {
            let (at, right) = strip::anchor(strip::Spot::Mark(i));
            overlay::menu_at(at, right, 300.0, folder_items(i));
        }
        Cmd::MoreMarks(from) => {
            let (at, _) = strip::anchor(strip::Spot::Exts);
            overlay::menu_at(at, true, 300.0, more_items(from));
        }
        Cmd::EditSpace(i) => overlay::panel_open(panel::Kind::Space(Some(i))),
        Cmd::MoveTab(index, to) => shell::move_tab(index, to),
        Cmd::MoveSpace(index, by) => shell::move_space(index, by),
        Cmd::SleepSpace(index) => shell::sleep_space(index),
        Cmd::Rail(side) => {
            store::set_setting("rail_side", json!(side));
            shell::relayout();
            overlay::toast(match side {
                "left" => "Rail on the left",
                "row" => "Rail as a third row",
                _ => "Rail on the right",
            });
        }
        Cmd::Spaces => {
            panel::section(2);
            shell::open_settings();
            overlay::tick();
        }
        Cmd::Split => shell::toggle_split(),
        Cmd::SplitWith(i) => shell::split_with(i),
        Cmd::Other => shell::focus_other(),
        Cmd::Narrow => shell::nudge_ratio(-0.04),
        Cmd::Widen => shell::nudge_ratio(0.04),
        Cmd::Space(i) => shell::switch_space(i),
        Cmd::NewSpace(name) => shell::new_space(&name, "layers", None),
        Cmd::AskSpace => overlay::panel_open(panel::Kind::Space(None)),
        Cmd::DropSpace(i) => shell::drop_space(i),
        Cmd::Themes => overlay::menu_at(strip::spot(strip::Spot::More), false, 220.0, theme_items()),
        Cmd::Theme(name) => {
            if paint::set_theme(&name) {
                store::set_setting("theme", json!(name));
                store::set_setting("accent", Value::Null);
                paint::set_accent(None);
                shell::refresh_all();
                crate::devtools::retheme();
            }
        }
        Cmd::Limits => overlay::panel_open(panel::Kind::Limits),
        Cmd::Settings => {
            if panel::page() >= 9 {
                panel::section(0);
            }
            shell::open_settings();
        }
        Cmd::History => {
            panel::section(9);
            shell::open_settings();
        }
        Cmd::Downloads => {
            panel::section(10);
            shell::open_settings();
        }
        Cmd::OpenDownload(id) => crate::downloads::open_id(id),
        Cmd::SleepOthers => shell::sleep_others(),
        Cmd::Extensions => {
            shell::exts_sync();
            overlay::panel_open(panel::Kind::Exts);
        }
        Cmd::Keys => {
            panel::section(4);
            shell::open_settings();
            overlay::tick();
        }
        Cmd::PinMarks => {
            if strip::side() == strip::Side::Row {
                return;
            }
            store::set_setting("rail_open", json!(!strip::kept()));
            shell::relayout();
        }
        Cmd::ShieldSite => {
            let host = shell::active_host();
            if host.is_empty() {
                return overlay::toast("Open a site first");
            }
            let mut off: Vec<String> = store::setting("shield_off")
                .and_then(|v| v.as_array().map(|list| list.iter().filter_map(|h| h.as_str().map(str::to_string)).collect()))
                .unwrap_or_default();
            let on = match off.iter().position(|h| *h == host) {
                Some(at) => {
                    off.remove(at);
                    true
                }
                None => {
                    off.push(host.clone());
                    false
                }
            };
            store::set_setting("shield_off", json!(off));
            block::spare(off);
            shell::reload_now(None);
            overlay::toast(&format!("Ad blocking {} for {host}", if on { "on" } else { "off" }));
        }
        Cmd::Fill => crate::vault::fill(),
        Cmd::SavePass => crate::vault::save(),
        Cmd::SaveOffer => crate::vault::take_offer(),
        Cmd::AllowNotify => crate::engine::notify_allow(),
        Cmd::Zoom(by) => {
            shell::zoom(by);
            strip::refresh();
            if by != 0 {
                strip::zoom_menu();
            }
        }
        Cmd::NotifySite => {
            if shell::is_private() {
                return overlay::toast("A private window can't change site notifications");
            }
            let host = shell::active_host();
            if host.is_empty() {
                return overlay::toast("Open a site first");
            }
            if store::setting("notify").and_then(|v| v.as_bool()) == Some(false) {
                return overlay::toast("Site notifications are off in Settings, Look");
            }
            let on = shell::notify_rule(&host) != Some(true);
            shell::notify_set(&host, on);
            shell::notify_sync(Some(&host), false);
            overlay::toast(&format!("{host} {} send notifications", if on { "can now" } else { "can no longer" }));
        }
        Cmd::Copy(text) => {
            crate::bar::copy(shell::window(), &text);
            overlay::toast("Copied");
        }
        Cmd::TileHide(url) => {
            store::hide_tile(&url);
            shell::refresh_all();
            overlay::toast("Hidden from the new tab page. Settings, Layout brings it back");
        }
        Cmd::TileShift(url, by) => {
            store::shift_tile(&url, by);
            shell::refresh_all();
        }
        Cmd::Marks => {
            panel::section(7);
            shell::open_settings();
            overlay::tick();
        }
        Cmd::MoveMark(index, by) => {
            store::move_mark(index, by);
            shell::refresh_all();
        }
        Cmd::Rewind => {
            let on = crate::rewind::toggle();
            overlay::toast(if on { "Rewind is on. Pages you read from now on become searchable, only on this computer" } else { "Rewind is off. What it already saved stays until you forget it" });
        }
        Cmd::RewindClear => {
            crate::rewind::clear();
            overlay::toast("Rewind forgot everything it saved");
        }
        Cmd::DefaultBrowser => {
            use std::os::windows::process::CommandExt;
            let _ = std::process::Command::new("cmd.exe").args(["/C", "start", "", "ms-settings:defaultapps"]).creation_flags(0x0800_0000).spawn();
            overlay::toast("Pick Nisli in the list that opened");
        }
        Cmd::Screenshot => shell::screenshot(),
        Cmd::Shield => {
            let on = block::toggle();
            shell::reload_now(None);
            overlay::toast(if on { "Ad blocking is on" } else { "Ad blocking is off" });
        }
    }
}

pub fn zoom_items() -> Vec<Item> {
    vec![row("Zoom in", "Ctrl +", Cmd::Zoom(1)), row("Zoom out", "Ctrl -", Cmd::Zoom(-1)), ruled(row("Back to 100%", "Ctrl 0", Cmd::Zoom(0)))]
}

pub fn site_items() -> Vec<Item> {
    let host = shell::active_host();
    let url = shell::address();
    let safe = url.starts_with("https://");
    let mut items = vec![row(if safe { "Secure" } else { "Not secure" }, &host, Cmd::Idle)];
    if !host.is_empty() {
        let ads = if !block::enabled() {
            "Ad blocking is off everywhere"
        } else if block::spared(&host) {
            "Block ads on this site"
        } else {
            "Allow ads on this site"
        };
        items.push(ruled(row(ads, "", if block::enabled() { Cmd::ShieldSite } else { Cmd::Shield })));
        let bell = if shell::notify_rule(&host) == Some(true) { "Stop notifications from this site" } else { "Allow notifications from this site" };
        items.push(row(bell, "", Cmd::NotifySite));
    }
    items.push(ruled(row("Copy address", "", Cmd::Copy(url))));
    items
}

fn row(text: &str, note: &str, cmd: Cmd) -> Item {
    Item { text: text.to_string(), note: note.to_string(), cmd, rule: false, icon: 0 }
}

fn ruled(mut item: Item) -> Item {
    item.rule = true;
    item
}

pub fn space_items(index: usize) -> Vec<Item> {
    let count = shell::space_count();
    let flat = strip::side() == strip::Side::Row;
    let mut items = vec![row("Edit name and icon", "", Cmd::EditSpace(index))];
    if index > 0 {
        items.push(row(if flat { "Move left" } else { "Move up" }, "", Cmd::MoveSpace(index, -1)));
    }
    if index + 1 < count {
        items.push(row(if flat { "Move right" } else { "Move down" }, "", Cmd::MoveSpace(index, 1)));
    }
    items.push(row("Put its tabs to sleep", "", Cmd::SleepSpace(index)));
    items.push(ruled(row("New workspace", "", Cmd::AskSpace)));
    if count > 1 {
        items.push(ruled(row("Delete workspace and its tabs", "", Cmd::DropSpace(index))));
    }
    items
}

fn theme_items() -> Vec<Item> {
    let now = store::setting("theme").and_then(|v| v.as_str().map(str::to_string)).unwrap_or_else(|| "Dusk".to_string());
    paint::THEMES.iter().map(|t| row(t.0, if t.0.eq_ignore_ascii_case(&now) { "on" } else { "" }, Cmd::Theme(t.0.to_string()))).collect()
}

pub fn main_items() -> Vec<Item> {
    vec![
        row("New tab", &keys("newtab"), Cmd::NewTab),
        row("New window", &keys("newwin"), Cmd::NewWindow),
        row("Private window", &keys("private"), Cmd::Private),
        row("Reopen closed tab", &keys("reopen"), Cmd::Reopen),
        ruled(row("History", &keys("history"), Cmd::History)),
        row("Downloads", &keys("downloads"), Cmd::Downloads),
        row("Extensions", "", Cmd::OpenNew("chrome://extensions/".into())),
        row("Settings", &keys("settings"), Cmd::Settings),
        row("Split view", &keys("split"), Cmd::Split),
        row(if strip::kept() { "Fold the rail away" } else { "Keep the rail open" }, &keys("shore"), Cmd::PinMarks),
        row("Sleep other tabs", &keys("sleep"), Cmd::SleepOthers),
        row("Manage workspaces", "", Cmd::Spaces),
        ruled(row("Theme", "", Cmd::Themes)),
        row("Limits", &keys("limits"), Cmd::Limits),
        row("Fill password", &keys("fill"), Cmd::Fill),
        row("Keyboard shortcuts", "", Cmd::Keys),
        row("Developer tools", "F12", Cmd::DevTools),
        row(
            if block::enabled() { "Ad blocking is on" } else { "Ad blocking is off" },
            &if block::enabled() { format!("{} blocked", block::count()) } else { "click to turn on".to_string() },
            Cmd::Shield,
        ),
    ]
}

pub fn tab_items(index: usize) -> Vec<Item> {
    let (pinned, muted) = shell::flags(index);
    let mut items = vec![
        row("New tab", &keys("newtab"), Cmd::NewTab),
        ruled(row("Reload", &keys("reload"), Cmd::Reload(index))),
        row("Duplicate", "", Cmd::Duplicate(index)),
        row(if pinned { "Unpin tab" } else { "Pin tab" }, "", Cmd::Pin(index)),
        row(if muted { "Unmute tab" } else { "Mute tab" }, "", Cmd::Mute(index)),
    ];
    if shell::count() > 1 {
        items.push(row("Open in split view", "", Cmd::SplitWith(index)));
        items.push(row("Move to new window", "", Cmd::MoveOut(index)));
    }
    for (i, space) in shell::space_briefs().into_iter().enumerate() {
        if !space.5 {
            items.push(row(&format!("Move to {}", space.0), "", Cmd::MoveTab(index, i)));
        }
    }
    items.push(ruled(row("Close", &keys("close"), Cmd::Close(index))));
    items.push(row("Close other tabs", "", Cmd::CloseOthers(index)));
    items.push(row("Close tabs to the right", "", Cmd::CloseRight(index)));
    items
}

pub fn mark_items(index: usize) -> Vec<Item> {
    let marks = store::marks();
    let Some(mark) = marks.get(index) else {
        return Vec::new();
    };
    let mut items = Vec::new();
    if !mark.url.is_empty() {
        items.push(row("Open", "", Cmd::Open(mark.url.clone())));
        items.push(row("Open in new tab", "", Cmd::OpenNew(mark.url.clone())));
    }
    if index > 0 {
        items.push(ruled(row("Move up", "", Cmd::MoveMark(index, -1))));
    }
    if index + 1 < marks.len() {
        let item = row("Move down", "", Cmd::MoveMark(index, 1));
        items.push(if index > 0 { item } else { ruled(item) });
    }
    items.push(ruled(row("Edit bookmarks", "", Cmd::Marks)));
    items.push(row("Remove", "", Cmd::Unmark(index)));
    items
}

pub fn tile_items(index: usize) -> Vec<Item> {
    let tiles = store::tiles();
    let Some(mark) = tiles.get(index) else {
        return Vec::new();
    };
    let mut items = vec![row("Open", "", Cmd::Open(mark.url.clone())), row("Open in new tab", "", Cmd::OpenNew(mark.url.clone()))];
    if index > 0 {
        items.push(ruled(row("Move left", "", Cmd::TileShift(mark.url.clone(), -1))));
    }
    if index + 1 < tiles.len() {
        let item = row("Move right", "", Cmd::TileShift(mark.url.clone(), 1));
        items.push(if index > 0 { item } else { ruled(item) });
    }
    items.push(ruled(row("Hide from this page", "", Cmd::TileHide(mark.url.clone()))));
    items.push(row("Edit bookmarks", "", Cmd::Marks));
    if let Some(at) = store::marks().iter().position(|m| m.url == mark.url) {
        items.push(row("Remove bookmark", "", Cmd::Unmark(at)));
    }
    items
}

fn more_items(from: usize) -> Vec<Item> {
    let mut out = Vec::new();
    for mark in store::marks().iter().skip(from) {
        if mark.url.is_empty() {
            for kid in mark.kids.iter().filter(|k| !k.url.is_empty()) {
                let key = store::host_key(&store::host(&kid.url));
                store::load_icon(key);
                out.push(Item { text: format!("{}: {}", mark.name, store::label(kid)), note: String::new(), cmd: Cmd::Open(kid.url.clone()), rule: false, icon: key });
            }
        } else {
            let key = store::host_key(&store::host(&mark.url));
            store::load_icon(key);
            out.push(Item { text: store::label(mark), note: String::new(), cmd: Cmd::Open(mark.url.clone()), rule: false, icon: key });
        }
    }
    out.truncate(20);
    out
}

fn folder_items(index: usize) -> Vec<Item> {
    fn flat(marks: &[store::Mark], depth: usize, out: &mut Vec<Item>) {
        for mark in marks {
            if mark.url.is_empty() {
                out.push(Item {
                    text: format!("{}{}", "   ".repeat(depth), mark.name),
                    note: String::new(),
                    cmd: Cmd::Idle,
                    rule: !out.is_empty(),
                    icon: 0,
                });
                flat(&mark.kids, depth + 1, out);
            } else {
                let key = store::host_key(&store::host(&mark.url));
                out.push(Item {
                    text: store::label(mark),
                    note: String::new(),
                    cmd: Cmd::Open(mark.url.clone()),
                    rule: false,
                    icon: {
                        store::load_icon(key);
                        key
                    },
                });
            }
        }
    }
    let mut out = Vec::new();
    if let Some(folder) = store::marks().get(index) {
        flat(&folder.kids, 0, &mut out);
    }
    out.truncate(18);
    out
}

pub fn chrome_key(code: i32, ctrl: bool, shift: bool, alt: bool) -> bool {
    let plain = !ctrl && !alt;
    match code {
        0x7B if plain && !shift => crate::devtools::toggle(),
        0x4A if ctrl && shift && !alt => crate::devtools::open(Some("console")),
        0x72 if plain => overlay::find_step(!shift),
        0x47 if ctrl && !alt => overlay::find_step(!shift),
        0x1B if plain && !shift => return overlay::end_find(),
        0x41 if ctrl && shift && !alt => run(Cmd::Bar),
        0x42 | 0x4F if ctrl && shift && !alt => run(Cmd::Marks),
        0x1B if ctrl && shift => run(Cmd::Limits),
        0x44 if alt && !ctrl && !shift => run(Cmd::Address),
        0x75 if plain && !shift => run(Cmd::Address),
        0x46 | 0x45 if alt && !ctrl && !shift => overlay::menu_at(strip::spot(strip::Spot::More), false, 260.0, main_items()),
        0x79 if plain && !shift => overlay::menu_at(strip::spot(strip::Spot::More), false, 260.0, main_items()),
        0x4D if ctrl && shift && !alt => {}
        0x49 if alt && shift && !ctrl => {}
        0x55 if ctrl && !shift && !alt => {
            let url = shell::address();
            if url.is_empty() || url.starts_with("view-source:") || url.starts_with("nisli:") {
                return true;
            }
            run(Cmd::OpenNew(format!("view-source:{url}")));
        }
        0x2E if ctrl && shift && !alt => run(Cmd::Settings),
        _ => return false,
    }
    true
}

pub fn hotkey(code: i32, ctrl: bool, shift: bool, alt: bool) -> bool {
    if !ctrl && !alt {
        return false;
    }
    let Some(key) = key_name(code) else {
        return false;
    };
    let held = mods(ctrl, shift, alt);
    let full = format!("{held}{key}");
    let digit = (0x31..=0x39).contains(&code).then(|| (code - 0x31) as usize);
    let many = digit.map(|_| format!("{held}Digit"));
    let custom = store::setting("keys");
    let off = store::setting("keys_off");
    for action in ACTIONS {
        if off.as_ref().and_then(Value::as_array).is_some_and(|list| list.iter().any(|x| x.as_str() == Some(action.id))) {
            continue;
        }
        let combo = custom.as_ref().and_then(|k| k.get(action.id)).and_then(Value::as_str).unwrap_or(action.keys);
        if !combo.is_empty() && (combo == full || many.as_deref() == Some(combo)) {
            run(cmd_of(action.id, digit.unwrap_or(0)));
            return true;
        }
    }
    false
}
