use crate::cmd::{self, Cmd};
use crate::{block, limit, overlay, paint, panel, shell, store, vault};
use cef::*;

const SHIFT: u32 = 1 << 1;
const CTRL: u32 = 1 << 2;
const ALT: u32 = 1 << 3;

wrap_app! {
    struct Nisli;

    impl App {
        fn on_before_command_line_processing(&self, process_type: Option<&CefString>, command_line: Option<&mut CommandLine>) {
            let main = process_type.is_none_or(|kind| kind.to_string().is_empty());
            let Some(line) = command_line.filter(|_| main) else {
                return;
            };
            for name in [
                "disable-domain-reliability",
                "disable-sync",
                "no-pings",
                "no-first-run",
                "no-default-browser-check",
                "disable-default-apps",
                "disable-client-side-phishing-detection",
                "disable-search-engine-choice-screen",
                "metrics-recording-only",
                "disable-component-update",
                "disable-crash-reporter",
                "disable-field-trial-config",
            ] {
                line.append_switch(Some(&CefString::from(name)));
            }
            let mut off = vec![
                "OptimizationHints",
                "OptimizationHintsFetching",
                "OptimizationGuideModelDownloading",
                "OptimizationHintsFetchingAnonymousDataConsent",
                "MediaRouter",
                "DialMediaRouteProvider",
                "Translate",
                "AutofillServerCommunication",
                "NetworkTimeServiceQuerying",
                "CertificateTransparencyComponentUpdater",
                "InterestFeedContentSuggestions",
                "PrivacySandboxSettings4",
                "BrowsingTopics",
                "FledgeInterestGroups",
                "AttributionReportingCrossAppWeb",
                "NetworkErrorLogging",
                "Reporting",
            ];
            if cfg!(debug_assertions) && std::env::var_os("NISLI_LOAD_EXT_FORCE").is_some() {
                off.push("DisableLoadExtensionCommandLineSwitch");
            }
            let key = CefString::from("disable-features");
            let had = CefString::from(&line.switch_value(Some(&key))).to_string();
            let list = if had.is_empty() { off.join(",") } else { format!("{had},{}", off.join(",")) };
            line.append_switch_with_value(Some(&CefString::from("disable-features")), Some(&CefString::from(list.as_str())));
            let on_key = CefString::from("enable-features");
            let on_had = CefString::from(&line.switch_value(Some(&on_key))).to_string();
            let on = if on_had.is_empty() { "OverlayScrollbar,FluentOverlayScrollbar".to_string() } else { format!("{on_had},OverlayScrollbar,FluentOverlayScrollbar") };
            line.append_switch_with_value(Some(&on_key), Some(&CefString::from(on.as_str())));
            if store::setting("plain_color").and_then(|v| v.as_bool()) == Some(true) {
                line.append_switch_with_value(Some(&CefString::from("force-color-profile")), Some(&CefString::from("srgb")));
            }
            if cfg!(debug_assertions) {
                if let Ok(path) = std::env::var("NISLI_LOAD_EXT") {
                    line.append_switch_with_value(Some(&CefString::from("load-extension")), Some(&CefString::from(path.as_str())));
                }
            }
        }

        fn browser_process_handler(&self) -> Option<BrowserProcessHandler> {
            Some(Boot::new())
        }
    }
}

wrap_browser_process_handler! {
    struct Boot;

    impl BrowserProcessHandler {
        fn on_context_initialized(&self) {
            if let Some(ctx) = request_context_get_global_context() {
                shell::hush(&ctx);
            }
            let urls: Vec<String> = std::env::args().skip(1).filter(|a| !a.starts_with("--")).collect();
            if !shell::start() && urls.is_empty() {
                shell::new_tab();
            }
            for url in urls {
                route(&url);
            }
        }

        fn on_already_running_app_relaunch(
            &self,
            command_line: Option<&mut CommandLine>,
            _current_directory: Option<&CefString>,
        ) -> ::std::os::raw::c_int {
            if let Some(cmd) = command_line {
                let mut list = CefStringList::new();
                cmd.arguments(Some(&mut list));
                shell::raise();
                for arg in list {
                    route(&arg.to_string());
                }
            }
            1
        }

        fn default_client(&self) -> Option<Client> {
            Some(client())
        }
    }
}

pub fn client() -> Client {
    Host::new()
}

pub fn side_client() -> Client {
    Side::new()
}

pub fn dev_client() -> Client {
    DevHost::new()
}

pub fn dev_watch() -> DevToolsMessageObserver {
    DevWatch::new()
}

wrap_dev_tools_message_observer! {
    struct DevWatch;

    impl DevToolsMessageObserver {
        fn on_dev_tools_message(&self, browser: Option<&mut Browser>, message: Option<&[u8]>) -> ::std::os::raw::c_int {
            if let (Some(browser), Some(message)) = (browser, message) {
                crate::devtools::relay(browser.identifier(), message);
            }
            1
        }
    }
}

wrap_client! {
    struct DevHost;

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(DevDisplay::new())
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(DevKeys::new())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(DevLife::new())
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(DevNav::new())
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(DevMenu::new())
        }

        fn drag_handler(&self) -> Option<DragHandler> {
            Some(DevDrag::new())
        }
    }
}

wrap_display_handler! {
    struct DevDisplay;

    impl DisplayHandler {
        fn on_console_message(
            &self,
            browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let (Some(browser), Some(message)) = (browser, message) else {
                return 0;
            };
            crate::devtools::message(browser.identifier(), &message.to_string()) as i32
        }
    }
}

wrap_keyboard_handler! {
    struct DevKeys;

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: Option<&mut sys::MSG>,
            _is_keyboard_shortcut: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let (Some(browser), Some(event)) = (browser, event) else {
                return 0;
            };
            if event.type_ != KeyEventType::RAWKEYDOWN {
                return 0;
            }
            let held = |bit: u32| event.modifiers & bit != 0;
            crate::devtools::key(browser.identifier(), event.windows_key_code, held(CTRL), held(SHIFT), held(ALT)) as i32
        }
    }
}

wrap_life_span_handler! {
    struct DevLife;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            _target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            1
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                crate::devtools::gone(browser.identifier());
            }
        }
    }
}

wrap_request_handler! {
    struct DevNav;

    impl RequestHandler {
        fn on_before_browse(
            &self,
            _browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _user_gesture: ::std::os::raw::c_int,
            _is_redirect: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let url = request.map(|r| CefString::from(&r.url()).to_string()).unwrap_or_default();
            let now = frame.map(|f| CefString::from(&f.url()).to_string()).unwrap_or_default();
            let away = !now.is_empty() && now != "about:blank" && now != url;
            (away || (!url.starts_with("file:") && !url.starts_with("about:"))) as i32
        }

        fn on_open_urlfrom_tab(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _target_url: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            1
        }
    }
}

wrap_context_menu_handler! {
    struct DevMenu;

    impl ContextMenuHandler {
        fn run_context_menu(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _params: Option<&mut ContextMenuParams>,
            _model: Option<&mut MenuModel>,
            callback: Option<&mut RunContextMenuCallback>,
        ) -> ::std::os::raw::c_int {
            if let Some(callback) = callback {
                callback.cancel();
            }
            1
        }
    }
}

wrap_drag_handler! {
    struct DevDrag;

    impl DragHandler {
        fn on_drag_enter(
            &self,
            _browser: Option<&mut Browser>,
            drag_data: Option<&mut DragData>,
            _mask: DragOperationsMask,
        ) -> ::std::os::raw::c_int {
            drag_data.is_some_and(|d| d.is_file() != 0 || d.is_link() != 0) as i32
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Rewind {
        id: i32,
        url: String,
        title: String,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if message_id != self.id {
                return;
            }
            let text = result.map(String::from_utf8_lossy).unwrap_or_default();
            crate::rewind::deliver(message_id, success != 0, &text, self.url.clone(), self.title.clone());
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Shot {
        id: i32,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if message_id != self.id {
                return;
            }
            let text = result.map(String::from_utf8_lossy).unwrap_or_default();
            crate::shot::deliver(message_id, success != 0, &text);
        }
    }
}

wrap_task! {
    struct FireAct {
        host: BrowserHost,
        id: i32,
        ext: String,
        target: String,
    }

    impl Task {
        fn execute(&self) {
            crate::exts::fire(&self.host, self.id, &self.ext, &self.target);
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Act {
        id: i32,
        ext: String,
    }

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if message_id != self.id || success == 0 {
                return;
            }
            let text = result.map(String::from_utf8_lossy).unwrap_or_default();
            let target = serde_json::from_str::<serde_json::Value>(&text).ok().and_then(|v| v.pointer("/targetInfo/targetId").and_then(|t| t.as_str()).map(str::to_string));
            if let (Some(target), Some(host)) = (target, browser.and_then(|b| b.host())) {
                let mut task = FireAct::new(host, message_id + 1, self.ext.clone(), target);
                post_task(ThreadId::UI, Some(&mut task));
            }
        }
    }
}

pub fn act_watch(id: i32, ext: String) -> DevToolsMessageObserver {
    Act::new(id, ext)
}

pub fn shot_watch(id: i32) -> DevToolsMessageObserver {
    Shot::new(id)
}

pub fn rewind_watch(id: i32, url: String, title: String) -> DevToolsMessageObserver {
    Rewind::new(id, url, title)
}

pub fn watch() -> DevToolsMessageObserver {
    Watch::new()
}

pub fn ward() -> DevToolsMessageObserver {
    Ward::new()
}

wrap_dev_tools_message_observer! {
    struct Ward;

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            let text = result.map(String::from_utf8_lossy).unwrap_or_default();
            shell::warded(message_id as u32, success != 0, &text);
        }
    }
}

wrap_dev_tools_message_observer! {
    struct Watch;

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            _browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            let text = result.map(String::from_utf8_lossy).unwrap_or_default();
            let playing = success != 0 && text.replace(' ', "").contains("\"value\":true");
            shell::answered(message_id as u32, playing);
        }
    }
}

pub fn vault_watch() -> DevToolsMessageObserver {
    VaultWatch::new()
}

wrap_dev_tools_message_observer! {
    struct VaultWatch;

    impl DevToolsMessageObserver {
        fn on_dev_tools_method_result(
            &self,
            browser: Option<&mut Browser>,
            message_id: ::std::os::raw::c_int,
            success: ::std::os::raw::c_int,
            result: Option<&[u8]>,
        ) {
            if let Some(browser) = browser {
                vault::answered(browser, message_id, success != 0, result.unwrap_or_default());
            }
        }
    }
}

pub fn icon_done(bid: i32, key: u64, alias: u64) -> DownloadImageCallback {
    IconDone::new(bid, key, alias, String::new(), 0)
}

pub fn mark_done(name: String, step: usize, key: u64) -> DownloadImageCallback {
    IconDone::new(-1, key, key, name, step)
}

fn route(arg: &str) {
    if let Some(text) = arg.strip_prefix("bar:") {
        overlay::open_with(text);
    } else if arg == "menu:" {
        cmd::run(Cmd::Extensions);
    } else if arg == "keys:" {
        cmd::run(Cmd::Keys);
    } else if let Some(index) = arg.strip_prefix("sleep:").and_then(|n| n.parse::<usize>().ok()) {
        shell::sleep(index.saturating_sub(1));
    } else if arg == "shore:" {
        overlay::shore_open();
    } else if let Some(index) = arg.strip_prefix("spaceedit:").and_then(|n| n.parse::<usize>().ok()) {
        cmd::run(if index == 0 { Cmd::AskSpace } else { Cmd::EditSpace(index - 1) });
    } else if arg == "home:" {
        shell::new_tab();
    } else if let Some(text) = arg.strip_prefix("find:").filter(|_| cfg!(debug_assertions)) {
        overlay::open_find();
        paint::edit(|s| {
            s.text = text.to_string();
            s.caret = text.len();
            s.chosen = false;
        });
        crate::bar::suggest();
    } else if arg == "dev:" && cfg!(debug_assertions) {
        crate::devtools::toggle();
    } else if let Some(view) = arg.strip_prefix("devview:").filter(|_| cfg!(debug_assertions)) {
        crate::devtools::open(Some(view));
    } else if arg == "devpick:" && cfg!(debug_assertions) {
        crate::devtools::pick();
    } else if let Some(at) = arg.strip_prefix("devat:").filter(|_| cfg!(debug_assertions)) {
        let mut p = at.split(',').filter_map(|n| n.parse::<i32>().ok());
        if let (Some(x), Some(y)) = (p.next(), p.next()) {
            crate::devtools::inspect_at(x, y);
        }
    } else if arg == "update:" && cfg!(debug_assertions) {
        crate::update::apply();
    } else if arg == "job:" && cfg!(debug_assertions) {
        println!("job members: {:?}", limit::members());
    } else if let Some(text) = arg.strip_prefix("toast:") {
        overlay::toast(text);
    } else if let Some(index) = arg.strip_prefix("space:").and_then(|n| n.parse::<usize>().ok()) {
        shell::switch_space(index.saturating_sub(1));
    } else if let Some(name) = arg.strip_prefix("newspace:") {
        shell::new_space(name, "layers", None);
    } else if let Some(url) = arg.strip_prefix("private:") {
        cmd::run(Cmd::Private);
        if !url.is_empty() {
            shell::in_newest(|| shell::navigate(url));
        }
    } else if let Some((key, value)) = arg.strip_prefix("flag:").and_then(|rest| rest.split_once('=')) {
        if let Ok(value) = serde_json::from_str(value) {
            store::set_setting(key, value);
            limit::apply();
            shell::throttle();
            shell::relayout();
        }
    } else if let Some(index) = arg.strip_prefix("set:").and_then(|n| n.parse::<usize>().ok()) {
        panel::section(index);
        shell::open_settings();
    } else if arg == "screenshot:" {
        cmd::run(Cmd::Screenshot);
    } else if arg == "shieldsite:" {
        cmd::run(Cmd::ShieldSite);
    } else if arg == "fill:" {
        vault::fill();
    } else if arg == "savepass:" {
        vault::save();
    } else if let Some(digits) = arg.strip_prefix("pin:") {
        for c in digits.chars() {
            panel::key(if c == 'e' { 0x0D } else { c as i32 }, false, false, false);
        }
    } else if let Some((what, path)) = arg.strip_prefix("data:").and_then(|rest| rest.split_once('=')).filter(|_| cfg!(debug_assertions)) {
        let file = std::path::Path::new(path);
        match what {
            "marksin" => crate::data::marks_from_file(file),
            "marksout" => crate::data::marks_to_file(file),
            "passin" => crate::data::passwords_from_file(file),
            "passout" => crate::data::passwords_to_file(file),
            "extsin" => crate::data::exts_from_file(file),
            "extsout" => crate::data::exts_to_file(file),
            "marksfrom" => crate::data::marks_from_browser(path.parse().unwrap_or(0)),
            "histfrom" => crate::data::history_from_browser(path.parse().unwrap_or(0)),
            "extsfrom" => crate::data::exts_from_browser(path.parse().unwrap_or(0)),
            _ => {}
        }
    } else if arg == "setpin:" {
        vault::set_pin();
    } else if let Some(text) = arg.strip_prefix("offer:") {
        overlay::offer(text, "Save", Cmd::Idle);
    } else if let Some(index) = arg.strip_prefix("tilectx:").and_then(|n| n.parse::<usize>().ok()) {
        overlay::menu_at([400.0, 300.0], false, 230.0, cmd::tile_items(index.saturating_sub(1)));
    } else if let Some(text) = arg.strip_prefix("type:") {
        for c in text.chars() {
            panel::typed(c);
        }
    } else if let Some((code, mods)) = arg.strip_prefix("barkey:").and_then(|rest| rest.split_once(',')).filter(|_| cfg!(debug_assertions)) {
        crate::bar::press(code.parse().unwrap_or(0), mods.contains('c'), mods.contains('s'), shell::window());
    } else if let Some(code) = arg.strip_prefix("key:").and_then(|n| n.parse::<i32>().ok()) {
        panel::key(code, false, false, false);
    } else if let Some((x, y)) = arg.strip_prefix("press:").and_then(|rest| rest.split_once(',')) {
        panel::press(x.parse().unwrap_or(0.0), y.parse().unwrap_or(0.0));
        panel::release();
    } else if arg == "settings:" {
        cmd::run(Cmd::Settings);
    } else if arg == "limits:" {
        cmd::run(Cmd::Limits);
    } else if arg == "split:" {
        shell::toggle_split();
    } else if arg == "win:" {
        shell::new_window();
    } else if let Some(by) = arg.strip_prefix("zoom:").and_then(|n| n.parse::<i32>().ok()).filter(|_| cfg!(debug_assertions)) {
        cmd::run(Cmd::Zoom(by));
    } else if let Some(index) = arg.strip_prefix("close:").and_then(|n| n.parse::<usize>().ok()) {
        shell::close(index.saturating_sub(1));
    } else if let Some(index) = arg.strip_prefix("out:").and_then(|n| n.parse::<usize>().ok()) {
        shell::move_out(index.saturating_sub(1));
    } else if let Some((kind, rest)) = arg.split_once("@").filter(|(kind, _)| matches!(*kind, "front" | "aim" | "drop")) {
        let numbers: Vec<i32> = rest.split(',').filter_map(|n| n.trim().parse().ok()).collect();
        shell::probe(kind, &numbers);
    } else if let Some(index) = arg.strip_prefix("ctx:").and_then(|n| n.parse::<usize>().ok()) {
        overlay::menu_at([300.0, 60.0], false, 250.0, cmd::tab_items(index.saturating_sub(1)));
    } else if let Some(index) = arg.strip_prefix("pintab:").and_then(|n| n.parse::<usize>().ok()) {
        shell::pin(index.saturating_sub(1));
    } else if let Some(id) = arg.strip_prefix("extact:").filter(|_| cfg!(debug_assertions)) {
        crate::exts::act(id);
    } else if let Some(url) = arg.strip_prefix("popup:") {
        shell::popup(url);
    } else if let Some(index) = arg.strip_prefix("tab:").and_then(|n| n.parse::<usize>().ok()) {
        shell::activate(index.saturating_sub(1));
    } else {
        shell::open(arg);
    }
}

wrap_download_image_callback! {
    struct IconDone {
        bid: i32,
        key: u64,
        alias: u64,
        name: String,
        step: usize,
    }

    impl DownloadImageCallback {
        fn on_download_image_finished(
            &self,
            _image_url: Option<&CefString>,
            _http_status_code: ::std::os::raw::c_int,
            image: Option<&mut Image>,
        ) {
            let got = image.and_then(|image| {
                let (mut w, mut h) = (0, 0);
                let pixels = image.as_bitmap(1.0, ColorType::RGBA_8888, AlphaType::POSTMULTIPLIED, Some(&mut w), Some(&mut h))?;
                let (data, size) = (pixels.raw_data(), pixels.size());
                if data.is_null() || w <= 0 || h <= 0 || size < (w * h * 4) as usize {
                    return None;
                }
                Some((w as u32, h as u32, unsafe { std::slice::from_raw_parts(data.cast::<u8>(), size) }.to_vec()))
            });
            let Some((w, h, rgba)) = got else {
                if self.bid < 0 {
                    shell::icon_missed(&self.name, self.step);
                }
                return;
            };
            if !shell::private_bid(self.bid) {
                store::save_icon(self.alias, w, h, &rgba);
            }
            paint::icons(&[self.alias, self.key], w, h, rgba);
            if self.bid >= 0 {
                shell::iconed(self.bid, self.key);
            } else {
                shell::fetched_one();
                shell::refresh_all();
            }
        }
    }
}

wrap_client! {
    struct Side;

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(SideDisplay::new())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(SideLife::new())
        }
    }
}

wrap_display_handler! {
    struct SideDisplay;

    impl DisplayHandler {
        fn on_auto_resize(&self, browser: Option<&mut Browser>, new_size: Option<&Size>) -> ::std::os::raw::c_int {
            if let (Some(browser), Some(size)) = (browser, new_size) {
                shell::panel_sized(browser, size.width, size.height);
            }
            1
        }
    }
}

wrap_life_span_handler! {
    struct SideLife;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            _window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            if let Some(url) = target_url {
                shell::open(&url.to_string());
            }
            1
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                shell::panel_opened(browser.clone());
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                shell::panel_closed(browser.identifier());
            }
        }
    }
}

wrap_client! {
    struct Host;

    impl Client {
        fn display_handler(&self) -> Option<DisplayHandler> {
            Some(Display::new())
        }

        fn life_span_handler(&self) -> Option<LifeSpanHandler> {
            Some(Life::new())
        }

        fn keyboard_handler(&self) -> Option<KeyboardHandler> {
            Some(Keys::new())
        }

        fn load_handler(&self) -> Option<LoadHandler> {
            Some(Load::new())
        }

        fn request_handler(&self) -> Option<RequestHandler> {
            Some(Requests::new())
        }

        fn download_handler(&self) -> Option<DownloadHandler> {
            Some(Saves::new())
        }

        fn focus_handler(&self) -> Option<FocusHandler> {
            Some(Focus::new())
        }

        fn permission_handler(&self) -> Option<PermissionHandler> {
            Some(Asks::new())
        }

        fn context_menu_handler(&self) -> Option<ContextMenuHandler> {
            Some(Menus::new())
        }

        fn find_handler(&self) -> Option<FindHandler> {
            Some(Finds::new())
        }
    }
}

thread_local! {
    static MENU_CB: std::cell::RefCell<Option<RunContextMenuCallback>> = const { std::cell::RefCell::new(None) };
}

pub fn ctx_take() -> Option<RunContextMenuCallback> {
    MENU_CB.with(|c| c.borrow_mut().take())
}

pub fn ctx_drop() {
    if let Some(cb) = ctx_take() {
        cb.cancel();
    }
}

pub fn ctx_fire(cb: Option<RunContextMenuCallback>, id: i32) {
    if let Some(cb) = cb {
        cb.cont(id, EventFlags::default());
    }
}

const DROP: [&str; 17] = [
    "inspect",
    "google",
    "lens",
    "qr code",
    "send to",
    "translate",
    "cast",
    "reading list",
    "search ",
    "incognito",
    "new window",
    "open link as",
    "open link in new tab",
    "open image in new tab",
    "open video in new tab",
    "open in new tab",
    "picture in picture",
];

fn clean(label: &str) -> String {
    let mut out = String::new();
    let mut chars = label.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '&' {
            if chars.peek() == Some(&'&') {
                chars.next();
                out.push('&');
            }
            continue;
        }
        out.push(c);
    }
    out
}

wrap_context_menu_handler! {
    struct Menus;

    impl ContextMenuHandler {
        fn run_context_menu(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            params: Option<&mut ContextMenuParams>,
            model: Option<&mut MenuModel>,
            callback: Option<&mut RunContextMenuCallback>,
        ) -> ::std::os::raw::c_int {
            let (Some(browser), Some(params), Some(model), Some(callback)) = (browser, params, model, callback) else {
                return 0;
            };
            let _scope = shell::scope_of(browser.identifier());
            let link = CefString::from(&params.link_url()).to_string();
            let source = CefString::from(&params.source_url()).to_string();
            let media = params.media_type();
            let private = shell::private_bid(browser.identifier());
            let mut items: Vec<overlay::Item> = Vec::new();
            let row = |text: &str, cmd: Cmd| overlay::Item { text: text.to_string(), note: String::new(), cmd, rule: false, icon: 0 };
            if !link.is_empty() && !link.starts_with("javascript:") {
                items.push(row("Open link in new tab", Cmd::OpenBack(link.clone())));
                items.push(row("Open link in new window", Cmd::OpenWindow(link.clone(), private)));
                if !private {
                    items.push(row("Open link in private window", Cmd::OpenWindow(link.clone(), true)));
                }
            }
            let media_ok = media == ContextMenuMediaType::IMAGE || media == ContextMenuMediaType::VIDEO;
            if media_ok && !source.is_empty() && !source.starts_with("data:") && !source.starts_with("blob:") {
                let what = if media == ContextMenuMediaType::IMAGE { "image" } else { "video" };
                let mut item = row(&format!("Open {what} in new tab"), Cmd::OpenBack(source.clone()));
                item.rule = !items.is_empty();
                items.push(item);
            }
            let mut list = CefStringList::new();
            params.dictionary_suggestions(Some(&mut list));
            let suggested: Vec<String> = list.into_iter().collect();
            let mut rule = !items.is_empty();
            for i in 0..model.count() {
                let kind = model.type_at(i);
                if kind == MenuItemType::SEPARATOR {
                    rule = !items.is_empty();
                    continue;
                }
                if kind != MenuItemType::COMMAND || model.is_visible_at(i) == 0 || model.is_enabled_at(i) == 0 {
                    continue;
                }
                let label = clean(&CefString::from(&model.label_at(i)).to_string());
                let low = label.to_lowercase();
                if label.is_empty() || (!suggested.contains(&label) && DROP.iter().any(|d| low.contains(d))) {
                    continue;
                }
                let mut item = row(&label, Cmd::Context(model.command_id_at(i)));
                item.rule = std::mem::take(&mut rule);
                items.push(item);
            }
            let mut look = row("Inspect", Cmd::Inspect(params.xcoord(), params.ycoord()));
            look.rule = !items.is_empty();
            items.push(look);
            if items.is_empty() {
                callback.cancel();
                return 1;
            }
            let page: windows_sys::Win32::Foundation::HWND = browser.host().map(|h| h.window_handle().0.cast()).unwrap_or(std::ptr::null_mut());
            let k = if page.is_null() { 1.0 } else { (unsafe { windows_sys::Win32::UI::HiDpi::GetDpiForWindow(page) }) as f32 / 96.0 };
            let mut at = windows_sys::Win32::Foundation::POINT { x: (params.xcoord() as f32 * k) as i32, y: (params.ycoord() as f32 * k) as i32 };
            unsafe {
                if page.is_null() {
                    windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut at);
                } else {
                    windows_sys::Win32::Graphics::Gdi::ClientToScreen(page, &mut at);
                }
                windows_sys::Win32::Graphics::Gdi::ScreenToClient(shell::window(), &mut at);
            }
            overlay::menu_at([at.x as f32, at.y as f32], false, 260.0, items);
            MENU_CB.with(|c| *c.borrow_mut() = Some(callback.clone()));
            1
        }
    }
}

wrap_find_handler! {
    struct Finds;

    impl FindHandler {
        fn on_find_result(
            &self,
            browser: Option<&mut Browser>,
            _identifier: ::std::os::raw::c_int,
            count: ::std::os::raw::c_int,
            _selection_rect: Option<&Rect>,
            active_match_ordinal: ::std::os::raw::c_int,
            _final_update: ::std::os::raw::c_int,
        ) {
            let _scope = browser.and_then(|b| shell::scope_of(b.identifier()));
            overlay::found(active_match_ordinal.max(0), count.max(0));
        }
    }
}

thread_local! {
    static ASKING: std::cell::RefCell<Option<(PermissionPromptCallback, String)>> = const { std::cell::RefCell::new(None) };
}

wrap_permission_handler! {
    struct Asks;

    impl PermissionHandler {
        fn on_show_permission_prompt(
            &self,
            browser: Option<&mut Browser>,
            _prompt_id: u64,
            requesting_origin: Option<&CefString>,
            requested_permissions: u32,
            callback: Option<&mut PermissionPromptCallback>,
        ) -> ::std::os::raw::c_int {
            if requested_permissions != 32768 {
                return 0;
            }
            let (Some(origin), Some(callback)) = (requesting_origin, callback) else {
                return 0;
            };
            let origin = origin.to_string();
            let host = store::host(&origin);
            match shell::notify_rule(&host) {
                Some(on) => {
                    shell::notify_answered(&origin);
                    callback.cont(if on { PermissionRequestResult::ACCEPT } else { PermissionRequestResult::DENY });
                }
                None => {
                    let _scope = browser.and_then(|b| shell::scope_of(b.identifier()));
                    overlay::offer(&format!("Let {} send you notifications?", overlay::short_host(&host)), "Allow", Cmd::AllowNotify);
                    if let Some((old, _)) = ASKING.with(|a| a.borrow_mut().replace((callback.clone(), origin))) {
                        old.cont(PermissionRequestResult::DISMISS);
                    }
                }
            }
            1
        }
    }
}

pub fn notify_dismiss() {
    if let Some((callback, _)) = ASKING.with(|a| a.borrow_mut().take()) {
        callback.cont(PermissionRequestResult::DISMISS);
    }
}

pub fn notify_allow() {
    if let Some((callback, origin)) = ASKING.with(|a| a.borrow_mut().take()) {
        if store::setting("notify").and_then(|v| v.as_bool()) == Some(false) {
            callback.cont(PermissionRequestResult::DISMISS);
            return overlay::toast("Site notifications are off in Settings, Look");
        }
        let host = store::host(&origin);
        shell::notify_set(&host, true);
        shell::notify_answered(&origin);
        callback.cont(PermissionRequestResult::ACCEPT);
        overlay::toast(&format!("{host} can send you notifications"));
    }
}

wrap_focus_handler! {
    struct Focus;

    impl FocusHandler {
        fn on_got_focus(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                shell::focused(browser.identifier());
            }
        }
    }
}

wrap_download_handler! {
    struct Saves;

    impl DownloadHandler {
        fn can_download(
            &self,
            _browser: Option<&mut Browser>,
            _url: Option<&CefString>,
            _request_method: Option<&CefString>,
        ) -> ::std::os::raw::c_int {
            1
        }

        fn on_before_download(
            &self,
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            suggested_name: Option<&CefString>,
            callback: Option<&mut BeforeDownloadCallback>,
        ) -> ::std::os::raw::c_int {
            let tab = browser.map(|b| (b.identifier(), b.has_document() != 0));
            let Some(callback) = callback else {
                if let Some((bid, page)) = tab {
                    shell::saving(bid, page);
                }
                return 0;
            };
            if download_item.as_ref().is_some_and(|d| CefString::from(&d.original_url()).to_string().starts_with("https://clients2.google.com/service/update2/crx")) {
                return 0;
            }
            let name = suggested_name.map(CefString::to_string).filter(|n| !n.is_empty()).unwrap_or_else(|| "download".to_string());
            let ask = store::setting("ask_save").and_then(|v| v.as_bool()).unwrap_or(false);
            let path = crate::downloads::free_path(&name);
            callback.cont(Some(&CefString::from(path.as_str())), ask as i32);
            if let (Some((bid, page)), Some(item)) = (tab, download_item.as_ref()) {
                crate::downloads::close_later(item.id(), bid, page);
            }
            1
        }

        fn on_download_updated(
            &self,
            browser: Option<&mut Browser>,
            download_item: Option<&mut DownloadItem>,
            callback: Option<&mut DownloadItemCallback>,
        ) {
            let private = browser.as_ref().is_some_and(|b| shell::private_bid(b.identifier()));
            let _scope = browser.and_then(|b| shell::scope_of(b.identifier()));
            if let Some(item) = download_item {
                crate::downloads::update(item, callback.as_deref(), private);
            }
        }
    }
}

wrap_request_handler! {
    struct Requests;

    impl RequestHandler {
        fn resource_request_handler(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            is_navigation: ::std::os::raw::c_int,
            _is_download: ::std::os::raw::c_int,
            request_initiator: Option<&CefString>,
            _disable_default_handling: Option<&mut ::std::os::raw::c_int>,
        ) -> Option<ResourceRequestHandler> {
            let sub = request.is_some_and(|r| r.resource_type() == ResourceType::SUB_FRAME);
            if (is_navigation != 0 && !sub) || !block::enabled() {
                return None;
            }
            let site = browser.and_then(|b| b.main_frame()).map(|f| CefString::from(&f.url()).to_string()).unwrap_or_default();
            if block::spared(&store::host(&site)) {
                return None;
            }
            Some(Guard::new(request_initiator.map(CefString::to_string).unwrap_or_default()))
        }

        fn on_open_urlfrom_tab(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            target_url: Option<&CefString>,
            target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let Some(url) = target_url.map(CefString::to_string).filter(|u| !u.is_empty()) else {
                return 0;
            };
            let bid = browser.as_ref().map(|b| b.identifier()).unwrap_or(-1);
            let _scope = shell::scope_of(bid);
            let private = shell::private_bid(bid);
            let d = target_disposition;
            if d == WindowOpenDisposition::NEW_BACKGROUND_TAB {
                shell::open_back(&url);
            } else if d == WindowOpenDisposition::NEW_FOREGROUND_TAB || d == WindowOpenDisposition::SINGLETON_TAB || d == WindowOpenDisposition::SWITCH_TO_TAB {
                shell::open(&url);
            } else if d == WindowOpenDisposition::NEW_WINDOW || d == WindowOpenDisposition::NEW_POPUP {
                shell::open_window(&url, private);
            } else if d == WindowOpenDisposition::OFF_THE_RECORD {
                shell::open_window(&url, true);
            } else {
                return 0;
            }
            1
        }
    }
}

wrap_resource_request_handler! {
    struct Guard {
        source: String,
    }

    impl ResourceRequestHandler {
        fn on_before_resource_load(
            &self,
            _browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            request: Option<&mut Request>,
            _callback: Option<&mut Callback>,
        ) -> ReturnValue {
            let Some(request) = request else {
                return ReturnValue::CONTINUE;
            };
            let kind = request.resource_type();
            let name = if kind == ResourceType::SCRIPT {
                "script"
            } else if kind == ResourceType::IMAGE || kind == ResourceType::FAVICON {
                "image"
            } else if kind == ResourceType::STYLESHEET {
                "stylesheet"
            } else if kind == ResourceType::XHR {
                "xmlhttprequest"
            } else if kind == ResourceType::SUB_FRAME {
                "subdocument"
            } else if kind == ResourceType::FONT_RESOURCE {
                "font"
            } else if kind == ResourceType::MEDIA {
                "media"
            } else if kind == ResourceType::PING || kind == ResourceType::CSP_REPORT {
                "ping"
            } else if kind == ResourceType::MAIN_FRAME {
                return ReturnValue::CONTINUE;
            } else {
                "other"
            };
            let url = CefString::from(&request.url()).to_string();
            if block::blocked(&url, &self.source, name) { ReturnValue::CANCEL } else { ReturnValue::CONTINUE }
        }
    }
}

wrap_load_handler! {
    struct Load;

    impl LoadHandler {
        fn on_loading_state_change(
            &self,
            browser: Option<&mut Browser>,
            is_loading: ::std::os::raw::c_int,
            can_go_back: ::std::os::raw::c_int,
            can_go_forward: ::std::os::raw::c_int,
        ) {
            if let Some(browser) = browser {
                shell::loading(browser.identifier(), is_loading != 0, can_go_back != 0, can_go_forward != 0);
            }
        }
    }
}

wrap_display_handler! {
    struct Display;

    impl DisplayHandler {
        fn on_title_change(&self, browser: Option<&mut Browser>, title: Option<&CefString>) {
            if let (Some(browser), Some(title)) = (browser, title) {
                shell::titled(browser.identifier(), title.to_string());
            }
        }

        fn on_console_message(
            &self,
            browser: Option<&mut Browser>,
            _level: LogSeverity,
            message: Option<&CefString>,
            _source: Option<&CefString>,
            _line: ::std::os::raw::c_int,
        ) -> ::std::os::raw::c_int {
            let Some(text) = message.map(|m| m.to_string()).filter(|t| t.starts_with("nisli-")) else {
                return 0;
            };
            let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
            if text == "nisli-playing" {
                shell::playing(bid);
                return 1;
            }
            let _scope = shell::scope_of(bid);
            vault::noticed(&text, bid) as i32
        }

        fn on_address_change(
            &self,
            browser: Option<&mut Browser>,
            frame: Option<&mut Frame>,
            url: Option<&CefString>,
        ) {
            let (Some(browser), Some(frame), Some(url)) = (browser, frame, url) else {
                return;
            };
            if frame.is_main() != 0 {
                shell::moved(browser.identifier(), url.to_string());
            }
        }

        fn on_favicon_urlchange(&self, browser: Option<&mut Browser>, icon_urls: Option<&mut CefStringList>) {
            let (Some(browser), Some(urls)) = (browser, icon_urls) else {
                return;
            };
            let raw: *mut sys::_cef_string_list_t = urls.into();
            if raw.is_null() {
                return;
            }
            let url = unsafe {
                let mut value: sys::cef_string_t = std::mem::zeroed();
                let got = (sys::cef_string_list_value(raw, 0, &mut value) > 0).then(|| CefString::from(std::ptr::from_ref(&value)).to_string());
                sys::cef_string_utf16_clear(&mut value);
                got
            };
            if let Some(url) = url {
                shell::favicon(browser.identifier(), url);
            }
        }
    }
}

wrap_life_span_handler! {
    struct Life;

    impl LifeSpanHandler {
        fn on_before_popup(
            &self,
            browser: Option<&mut Browser>,
            _frame: Option<&mut Frame>,
            _popup_id: ::std::os::raw::c_int,
            _target_url: Option<&CefString>,
            _target_frame_name: Option<&CefString>,
            _target_disposition: WindowOpenDisposition,
            _user_gesture: ::std::os::raw::c_int,
            _popup_features: Option<&PopupFeatures>,
            window_info: Option<&mut WindowInfo>,
            _client: Option<&mut Option<Client>>,
            _settings: Option<&mut BrowserSettings>,
            _extra_info: Option<&mut Option<DictionaryValue>>,
            _no_javascript_access: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let _scope = browser.and_then(|b| shell::scope_of(b.identifier()));
            if let Some(info) = window_info {
                *info = shell::child_info();
            }
            0
        }

        fn on_after_created(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                shell::attach(browser.clone());
            }
        }

        fn on_before_close(&self, browser: Option<&mut Browser>) {
            if let Some(browser) = browser {
                vault::gone(browser.identifier());
                shell::detach(browser.identifier());
            }
        }
    }
}

wrap_keyboard_handler! {
    struct Keys;

    impl KeyboardHandler {
        fn on_pre_key_event(
            &self,
            browser: Option<&mut Browser>,
            event: Option<&KeyEvent>,
            _os_event: Option<&mut sys::MSG>,
            _is_keyboard_shortcut: Option<&mut ::std::os::raw::c_int>,
        ) -> ::std::os::raw::c_int {
            let Some(event) = event else {
                return 0;
            };
            if event.type_ != KeyEventType::RAWKEYDOWN {
                return 0;
            }
            let held = |bit: u32| event.modifiers & bit != 0;
            let bid = browser.map(|b| b.identifier()).unwrap_or(-1);
            let _scope = shell::scope_of(bid);
            let (code, ctrl, shift, alt) = (event.windows_key_code, held(CTRL), held(SHIFT), held(ALT));
            if overlay::intro_skip() {
                return 1;
            }
            if crate::devtools::page_key(bid, code) {
                return 1;
            }
            if cmd::hotkey(code, ctrl, shift, alt) {
                return 1;
            }
            cmd::chrome_key(code, ctrl, shift, alt) as i32
        }
    }
}

pub fn run(sandbox: *mut std::ffi::c_void) -> i32 {
    let _ = api_hash(sys::CEF_API_VERSION_LAST, 0);

    let args = args::Args::new();
    let Some(cmd) = args.as_cmd_line() else {
        return 1;
    };
    let is_browser = cmd.has_switch(Some(&CefString::from("type"))) != 1;
    let code = execute_process(Some(args.as_main_args()), None, sandbox.cast());
    if !is_browser {
        return code;
    }

    let root = std::env::var("NISLI_DATA").unwrap_or_else(|_| {
        let data = std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into());
        format!("{data}\\Nisli")
    });
    let port = std::env::var("NISLI_DEBUG_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(0);
    let settings = Settings {
        no_sandbox: sandbox.is_null() as i32,
        root_cache_path: CefString::from(root.as_str()),
        persist_session_cookies: 1,
        remote_debugging_port: port,
        background_color: 0xFF14161B,
        log_severity: LogSeverity::ERROR,
        ..Default::default()
    };

    crate::paint::prewarm();
    store::init(&root);
    crate::downloads::load();
    crate::update::start(&root);
    crate::news::init();
    limit::start();
    block::start(root.clone());
    let _ = std::fs::remove_dir_all(std::path::Path::new(&root).join("Default").join("Sessions"));
    let mut app = Nisli::new();
    if initialize(Some(args.as_main_args()), Some(&settings), Some(&mut app), sandbox.cast()) != 1 {
        return 1;
    }
    run_message_loop();
    shutdown();
    limit::release();
    crate::update::relaunch();
    0
}
