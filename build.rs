use embed_manifest::new_manifest;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/nisli.ico");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_none() {
        return;
    }
    let mut res = winresource::WindowsResource::new();
    res.set_icon("assets/nisli.ico");
    res.set("ProductName", "Nisli");
    res.set("FileDescription", "Nisli");
    res.set("OriginalFilename", "nisli.exe");
    res.set("InternalName", "nisli");
    res.compile().expect("icon");

    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let target = out.ancestors().nth(3).unwrap().to_path_buf();
    let exe = target.join("nisli.exe");
    println!("cargo:rerun-if-changed={}", exe.display());
    let cef = PathBuf::from(std::env::var("CEF_PATH").unwrap_or_default());
    let console = std::env::var("PROFILE").as_deref() == Ok("debug") && std::env::var_os("NISLI_GUI").is_none();
    let boot = find_boot(&cef, if console { "bootstrapc.exe" } else { "bootstrap.exe" });
    let Some(boot) = boot else {
        println!("cargo:warning=bootstrap.exe not found under CEF_PATH, nisli.exe not refreshed");
        return;
    };
    println!("cargo:rerun-if-changed={}", boot.display());
    let staged = target.join("nisli.exe.new");
    if let Err(e) = std::fs::copy(&boot, &staged) {
        println!("cargo:warning=could not stage nisli.exe: {e}");
        return;
    }
    let res_file = std::fs::read_dir(&out).ok().and_then(|d| d.filter_map(Result::ok).map(|e| e.path()).find(|p| p.extension().is_some_and(|x| x == "res")));
    let manifest = Some(new_manifest("Nisli").to_string().into_bytes());
    if let Err(e) = brand(&staged, res_file.as_deref(), manifest.as_deref()) {
        println!("cargo:warning=could not brand nisli.exe: {e}");
    }
    if let Err(e) = std::fs::rename(&staged, &exe) {
        println!("cargo:warning=nisli.exe is in use, close Nisli and build again ({e})");
        let _ = std::fs::remove_file(&staged);
    }
}

fn find_boot(cef: &Path, name: &str) -> Option<PathBuf> {
    let direct = cef.join(name);
    if direct.exists() {
        return Some(direct);
    }
    let mut stack = vec![cef.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir).ok()?.filter_map(Result::ok) {
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else if path.file_name().is_some_and(|n| n == name) {
                return Some(path);
            }
        }
    }
    None
}

struct Entry {
    kind: u16,
    id: u16,
    lang: u16,
    data: Vec<u8>,
}

fn word(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn dword(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn ident(b: &[u8], at: usize) -> (Option<u16>, usize) {
    if word(b, at) == 0xFFFF {
        return (Some(word(b, at + 2)), at + 4);
    }
    let mut p = at;
    while word(b, p) != 0 {
        p += 2;
    }
    (None, p + 2)
}

fn parse(bytes: &[u8]) -> Vec<Entry> {
    let mut list = Vec::new();
    let mut at = 0;
    while at + 8 <= bytes.len() {
        let size = dword(bytes, at) as usize;
        let head = dword(bytes, at + 4) as usize;
        let (kind, p) = ident(bytes, at + 8);
        let (id, p) = ident(bytes, p);
        let p = (p + 3) & !3;
        let lang = word(bytes, p + 6);
        let start = at + head;
        if let (Some(kind), Some(id)) = (kind, id) {
            if size > 0 && start + size <= bytes.len() {
                list.push(Entry { kind, id, lang, data: bytes[start..start + size].to_vec() });
            }
        }
        at = (start + size + 3) & !3;
    }
    list
}

#[cfg(windows)]
fn brand(exe: &Path, res: Option<&Path>, manifest: Option<&[u8]>) -> Result<(), String> {
    use windows_sys::Win32::System::LibraryLoader::{BeginUpdateResourceW, EndUpdateResourceW, UpdateResourceW};
    let wide: Vec<u16> = exe.as_os_str().to_string_lossy().encode_utf16().chain(std::iter::once(0)).collect();
    let entries = match res {
        Some(p) => parse(&std::fs::read(p).map_err(|e| e.to_string())?),
        None => Vec::new(),
    };
    unsafe {
        let h = BeginUpdateResourceW(wide.as_ptr(), 0);
        if h.is_null() {
            return Err("BeginUpdateResource failed".into());
        }
        let put = |kind: u16, id: u16, lang: u16, data: Option<&[u8]>| {
            let (ptr, len) = match data {
                Some(d) => (d.as_ptr() as *const core::ffi::c_void, d.len() as u32),
                None => (std::ptr::null(), 0),
            };
            UpdateResourceW(h, kind as usize as *const u16, id as usize as *const u16, lang, ptr, len);
        };
        if entries.iter().any(|e| e.kind == 14) {
            for icon in 1..=8u16 {
                put(3, icon, 1033, None);
            }
            put(14, 32512, 1033, None);
        }
        if entries.iter().any(|e| e.kind == 16) {
            put(16, 1, 1033, None);
        }
        for e in &entries {
            if matches!(e.kind, 3 | 14 | 16) {
                put(e.kind, e.id, e.lang, Some(&e.data));
            }
        }
        if let Some(m) = manifest {
            put(24, 1, 1033, Some(m));
        }
        if EndUpdateResourceW(h, 0) == 0 {
            return Err("EndUpdateResource failed".into());
        }
    }
    Ok(())
}

#[cfg(not(windows))]
fn brand(_: &Path, _: Option<&Path>, _: Option<&[u8]>) -> Result<(), String> {
    Ok(())
}
