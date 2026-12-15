#![windows_subsystem = "windows"]

mod ui;

use std::env;
use std::fs;
use std::io::Cursor;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = env!("NISLI_VERSION");
const MAGIC: &[u8; 8] = b"NISLIPAY";
const NO_WINDOW: u32 = 0x0800_0000;
const UNINSTALL_KEY: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\Nisli";

fn local_appdata() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default())
}

pub fn install_dir() -> PathBuf {
    local_appdata().join("Programs").join("Nisli")
}

fn start_menu() -> PathBuf {
    PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(r"Microsoft\Windows\Start Menu\Programs").join("Nisli.lnk")
}

fn desktop() -> PathBuf {
    PathBuf::from(env::var_os("USERPROFILE").unwrap_or_default()).join("Desktop").join("Nisli.lnk")
}

fn payload_range(exe: &[u8]) -> Option<(usize, usize)> {
    if exe.len() < 16 || &exe[exe.len() - 8..] != MAGIC {
        return None;
    }
    let size = u64::from_le_bytes(exe[exe.len() - 16..exe.len() - 8].try_into().ok()?) as usize;
    let end = exe.len() - 16;
    if size > end {
        return None;
    }
    Some((end - size, end))
}

fn hidden(program: &str, args: &[&str]) -> bool {
    Command::new(program).args(args).creation_flags(NO_WINDOW).status().map(|s| s.success()).unwrap_or(false)
}

fn shortcut(link: &Path, target: &Path, dir: &Path) {
    let script = format!(
        "$s=(New-Object -ComObject WScript.Shell).CreateShortcut('{}');$s.TargetPath='{}';$s.WorkingDirectory='{}';$s.IconLocation='{},0';$s.Save()",
        link.display(),
        target.display(),
        dir.display(),
        target.display()
    );
    hidden("powershell.exe", &["-NoProfile", "-NonInteractive", "-Command", &script]);
}

fn dir_bytes(dir: &Path) -> u64 {
    let mut total = 0u64;
    if let Ok(entries) = fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                total += dir_bytes(&path);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

fn register(dir: &Path) {
    let exe = dir.join("nisli.exe");
    let uninstaller = dir.join("uninstall.exe");
    let entries: Vec<(&str, &str, String)> = vec![
        ("DisplayName", "REG_SZ", "Nisli".into()),
        ("DisplayVersion", "REG_SZ", VERSION.into()),
        ("Publisher", "REG_SZ", "Nisli".into()),
        ("InstallLocation", "REG_SZ", dir.display().to_string()),
        ("DisplayIcon", "REG_SZ", exe.display().to_string()),
        ("UninstallString", "REG_SZ", format!("\"{}\"", uninstaller.display())),
        ("NoModify", "REG_DWORD", "1".into()),
        ("NoRepair", "REG_DWORD", "1".into()),
        ("EstimatedSize", "REG_DWORD", (dir_bytes(dir) / 1024).to_string()),
    ];
    for (name, kind, value) in entries {
        hidden("reg.exe", &["add", UNINSTALL_KEY, "/v", name, "/t", kind, "/d", &value, "/f"]);
    }
}

const CLIENT_KEY: &str = r"HKCU\Software\Clients\StartMenuInternet\Nisli";
const CLASS_KEYS: [&str; 2] = [r"HKCU\Software\Classes\NisliHTML", r"HKCU\Software\Classes\NisliURL"];

fn reg_set(key: &str, name: Option<&str>, value: &str) {
    match name {
        Some(n) => hidden("reg.exe", &["add", key, "/v", n, "/t", "REG_SZ", "/d", value, "/f"]),
        None => hidden("reg.exe", &["add", key, "/ve", "/t", "REG_SZ", "/d", value, "/f"]),
    };
}

fn register_browser(exe: &Path) {
    let exe_s = exe.display().to_string();
    let command = format!("\"{exe_s}\" \"%1\"");
    let icon = format!("{exe_s},0");
    for (key, label) in [(CLASS_KEYS[0], "Nisli HTML Document"), (CLASS_KEYS[1], "Nisli URL")] {
        reg_set(key, None, label);
        if key.ends_with("URL") {
            reg_set(key, Some("URL Protocol"), "");
        }
        reg_set(&format!(r"{key}\DefaultIcon"), None, &icon);
        reg_set(&format!(r"{key}\shell\open\command"), None, &command);
    }
    reg_set(CLIENT_KEY, None, "Nisli");
    reg_set(&format!(r"{CLIENT_KEY}\DefaultIcon"), None, &icon);
    reg_set(&format!(r"{CLIENT_KEY}\shell\open\command"), None, &format!("\"{exe_s}\""));
    let caps = format!(r"{CLIENT_KEY}\Capabilities");
    reg_set(&caps, Some("ApplicationName"), "Nisli");
    reg_set(&caps, Some("ApplicationDescription"), "A quiet browser, built in Rust");
    reg_set(&caps, Some("ApplicationIcon"), &icon);
    for scheme in ["http", "https"] {
        reg_set(&format!(r"{caps}\URLAssociations"), Some(scheme), "NisliURL");
    }
    for ext in [".html", ".htm", ".xhtml", ".svg", ".webp"] {
        reg_set(&format!(r"{caps}\FileAssociations"), Some(ext), "NisliHTML");
    }
    reg_set(r"HKCU\Software\RegisteredApplications", Some("Nisli"), r"Software\Clients\StartMenuInternet\Nisli\Capabilities");
}

fn unregister_browser() {
    hidden("reg.exe", &["delete", CLIENT_KEY, "/f"]);
    for key in CLASS_KEYS {
        hidden("reg.exe", &["delete", key, "/f"]);
    }
    hidden("reg.exe", &["delete", r"HKCU\Software\RegisteredApplications", "/v", "Nisli", "/f"]);
}

pub fn running_in(dir: &Path) -> bool {
    let probe = dir.join("nisli.dll");
    probe.exists() && fs::OpenOptions::new().write(true).open(&probe).is_err()
}

fn extract(payload: &[u8], dir: &Path, progress: &dyn Fn(f32)) -> Result<(), String> {
    let mut archive = zip::ZipArchive::new(Cursor::new(payload)).map_err(|e| e.to_string())?;
    fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let total = archive.len().max(1) as f32;
    for i in 0..archive.len() {
        let mut file = archive.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = file.enclosed_name() else { continue };
        let out = dir.join(rel);
        if file.is_dir() {
            fs::create_dir_all(&out).map_err(|e| e.to_string())?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
            let mut target = fs::File::create(&out).map_err(|e| format!("{}: {e}", out.display()))?;
            std::io::copy(&mut file, &mut target).map_err(|e| e.to_string())?;
        }
        progress(i as f32 / total);
    }
    Ok(())
}

pub fn do_install(desktop_link: bool, progress: &dyn Fn(f32)) -> Result<(), String> {
    let exe_path = env::current_exe().map_err(|e| e.to_string())?;
    let bytes = fs::read(&exe_path).map_err(|e| e.to_string())?;
    let (start, end) = payload_range(&bytes).ok_or("this setup file is damaged, download it again")?;
    let dir = install_dir();
    if running_in(&dir) {
        return Err("Nisli is open. Close it and run setup again.".into());
    }
    extract(&bytes[start..end], &dir, progress)?;
    fs::write(dir.join("uninstall.exe"), &bytes[..start]).map_err(|e| e.to_string())?;
    let app = dir.join("nisli.exe");
    shortcut(&start_menu(), &app, &dir);
    if desktop_link {
        shortcut(&desktop(), &app, &dir);
    }
    register(&dir);
    register_browser(&app);
    progress(1.0);
    Ok(())
}

pub fn launch_app() {
    let dir = install_dir();
    let _ = Command::new(dir.join("nisli.exe")).current_dir(&dir).spawn();
}

fn safe_target(dir: &Path) -> bool {
    dir == install_dir() && dir.file_name().map(|n| n == "Nisli").unwrap_or(false)
}

pub fn start_removal(wipe: bool) -> Result<(), String> {
    let me = env::current_exe().map_err(|e| e.to_string())?;
    let dir = me.parent().map(Path::to_path_buf).ok_or("no folder")?;
    if !safe_target(&dir) {
        return Err("run uninstall from the installed Nisli folder".into());
    }
    if running_in(&dir) {
        return Err("Nisli is open. Close it and try again.".into());
    }
    let temp = env::temp_dir().join("nisli-remove.exe");
    fs::copy(&me, &temp).map_err(|_| "could not start the remover".to_string())?;
    let mut cmd = Command::new(&temp);
    cmd.arg("--remove").arg(&dir).creation_flags(NO_WINDOW);
    if wipe {
        cmd.arg("--wipe");
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}

fn remove(dir: &Path, wipe: bool) {
    if !safe_target(dir) {
        return;
    }
    for _ in 0..40 {
        if fs::remove_dir_all(dir).is_ok() || !dir.exists() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    let _ = fs::remove_file(start_menu());
    let _ = fs::remove_file(desktop());
    hidden("reg.exe", &["delete", UNINSTALL_KEY, "/f"]);
    unregister_browser();
    if wipe {
        let data = local_appdata().join("Nisli");
        if data.file_name().map(|n| n == "Nisli").unwrap_or(false) {
            let _ = fs::remove_dir_all(data);
        }
    }
    let temp = env::temp_dir().join("nisli-remove.exe");
    let _ = Command::new("cmd.exe").args(["/C", "ping -n 3 127.0.0.1 >nul & del /f /q"]).arg(&temp).creation_flags(NO_WINDOW).spawn();
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let silent = args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a == "--silent");
    if let Some(pos) = args.iter().position(|a| a == "--remove") {
        if let Some(dir) = args.get(pos + 1) {
            remove(Path::new(dir), args.iter().any(|a| a == "--wipe"));
        }
        return;
    }
    let uninstalling = env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.eq_ignore_ascii_case("uninstall.exe"))).unwrap_or(false) || args.iter().any(|a| a == "--uninstall");
    if silent {
        if uninstalling {
            let _ = start_removal(false);
        } else {
            let _ = do_install(true, &|_| {});
        }
        return;
    }
    ui::run(uninstalling);
}
