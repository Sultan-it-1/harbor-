use std::path::{Path, PathBuf};

fn main() {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();

    if target_os == "windows" {
        // The mpv import library and DLL the Tauri app already fetches (pnpm run setup:libmpv).
        let libmpv = manifest.join("../src-tauri/libmpv");
        if libmpv.join("mpv.lib").exists() {
            println!("cargo:rustc-link-search=native={}", libmpv.display());
        }
        if !libmpv.join("libmpv-2.dll").exists() {
            println!("cargo:warning=libmpv-2.dll is not in src-tauri/libmpv; run `pnpm run setup:libmpv` (needed to run Harbor).");
        }
        windows_resources();
    }

    if target_os == "linux" {
        let from_pkg_config = std::process::Command::new("pkg-config")
            .args(["--variable=libdir", "mpv"])
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
            .filter(|d| !d.is_empty() && Path::new(d).exists());
        let dir = from_pkg_config.or_else(|| {
            ["/usr/lib/x86_64-linux-gnu", "/usr/lib/aarch64-linux-gnu", "/usr/lib", "/usr/lib64", "/usr/local/lib"]
                .into_iter()
                .find(|d| ["libmpv.so", "libmpv.so.2", "libmpv.so.1"].iter().any(|f| Path::new(d).join(f).exists()))
                .map(String::from)
        });
        match dir {
            Some(d) => println!("cargo:rustc-link-search=native={d}"),
            None => panic!("libmpv not found: install libmpv-dev (Debian/Ubuntu) or mpv-libs-devel (Fedora)."),
        }
    }
    println!("cargo:rerun-if-changed=build.rs");
}

#[cfg(windows)]
fn windows_resources() {
    // The icon and version details shown in Explorer and Task Manager.
    let mut res = winresource::WindowsResource::new();
    res.set_icon("../src-tauri/icons/icon.ico");
    res.set("ProductName", "Harbor");
    res.set("FileDescription", "Harbor");
    res.set("CompanyName", "Harbor");
    res.set("LegalCopyright", "Copyright (c) 2026 Harbor");
    if let Err(e) = res.compile() {
        println!("cargo:warning=could not embed the icon: {e}");
    }
}

#[cfg(not(windows))]
fn windows_resources() {}
