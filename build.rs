use std::{env, process::Command};
fn main() {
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
