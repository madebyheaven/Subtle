use std::{env, process::Command};
fn main() {
    use sha2::{Digest, Sha256};
    // Only packaged files with the original content qualify for automatic removal.
    let mut manifest = String::new();
    for file in [
        "README.md",
        "engine/Assets/SplashScreen.jpeg",
        "engine/Assets/SplashScreen.scale-400.jpeg",
        "engine/ExplorerHooks.dll",
        "engine/ExplorerTAP.dll",
        "engine/LICENSE.md",
        "engine/ProgramLog.dll",
        "engine/TranslucentTB.exe",
        "engine/Xaml.dll",
        "engine/resources.pri",
        "licenses/CPUI-LICENSE.txt",
        "licenses/CPUI-NOTICE.txt",
        "licenses/Dependencies.txt",
        "licenses/Inter-LICENSE.txt",
    ] {
        println!("cargo:rerun-if-changed={file}");
        let digest = Sha256::digest(std::fs::read(file).unwrap());
        manifest.push_str(&format!("{digest:x} {file}\n"));
    }
    std::fs::write(
        std::path::PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("files.txt"),
        manifest,
    )
    .unwrap();

    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    for f in ["app.rc", "subtle.ico", "app.manifest"] {
        println!("cargo:rerun-if-changed={f}")
    }
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let out = format!(
        "{}/app.{}",
        env::var("OUT_DIR").unwrap(),
        if msvc { "res" } else { "o" }
    );
    let status = if msvc {
        println!("cargo:rustc-link-arg=/MANIFEST:NO");
        Command::new("rc.exe")
            .args(["/fo", &out, "app.rc"])
            .status()
    } else {
        Command::new(env::var("WINDRES").unwrap_or("x86_64-w64-mingw32-windres".into()))
            .args(["app.rc", "-O", "coff", "-o", &out])
            .status()
    };
    assert!(status
        .expect("Windows resource compiler required")
        .success());
    println!("cargo:rustc-link-arg={out}");
}
