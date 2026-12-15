fn main() {
    let version = std::env::var("NISLI_VERSION").unwrap_or_else(|_| "0.1.0".into());
    println!("cargo:rustc-env=NISLI_VERSION={version}");
    println!("cargo:rerun-if-env-changed=NISLI_VERSION");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/nisli.ico");
        res.set("ProductName", "Nisli");
        res.set("FileDescription", "Nisli setup");
        res.set("ProductVersion", &version);
        res.set("FileVersion", &version);
        res.compile().unwrap();
    }
}
