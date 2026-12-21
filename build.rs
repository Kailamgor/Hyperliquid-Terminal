// Embed assets/icon.ico into the Windows exe (2.9.32).
// No extra crate: use windres (GNU) or rc.exe (MSVC) when
// present; missing tool only warns, build still succeeds.
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let assets = manifest.join("assets");
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let env = std::env::var("CARGO_CFG_TARGET_ENV").unwrap_or_default();
    if env == "msvc" {
        let res = out.join("icon.res");
        let ok = Command::new("rc.exe")
            .arg(format!("/fo{}", res.display()))
            .arg(assets.join("icon.rc"))
            .current_dir(&assets)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg={}", res.display());
        } else {
            println!("cargo:warning=rc.exe not found; exe icon not embedded");
        }
    } else {
        let obj = out.join("icon.o");
        let windres = std::env::var("WINDRES")
            .unwrap_or_else(|_| "x86_64-w64-mingw32-windres".into());
        let ok = Command::new(&windres)
            .arg(assets.join("icon.rc"))
            .arg("-O").arg("coff")
            .arg("-o").arg(&obj)
            .current_dir(&assets)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok {
            println!("cargo:rustc-link-arg={}", obj.display());
        } else {
            println!("cargo:warning=windres not found; exe icon not embedded");
        }
    }
}
