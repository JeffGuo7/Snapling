use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if target == "macos" {
        println!("cargo:rerun-if-changed=src/platform/unix/vision.m");
        // Cross-target cargo check validates Rust without pretending to link an Apple SDK.
        if env::var("HOST").unwrap().ends_with("-apple-darwin") {
            let object = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("vision.o");
            let arch = if env::var("CARGO_CFG_TARGET_ARCH").unwrap() == "aarch64" {
                "arm64"
            } else {
                "x86_64"
            };
            assert!(
                Command::new("xcrun")
                    .args([
                        "clang",
                        "-fobjc-arc",
                        "-Os",
                        "-arch",
                        arch,
                        "-mmacosx-version-min=12.0",
                        "-c",
                        "src/platform/unix/vision.m",
                        "-o"
                    ])
                    .arg(&object)
                    .status()
                    .unwrap()
                    .success()
            );
            println!("cargo:rustc-link-arg={}", object.display());
            println!("cargo:rustc-link-lib=objc");
            for framework in ["Foundation", "AppKit", "CoreGraphics", "Security", "Vision"] {
                println!("cargo:rustc-link-lib=framework={framework}");
            }
        }
    }
    if target != "windows" {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in ["snapling.ico", "translate.ico", "capture.ico"] {
        println!("cargo:rerun-if-changed=assets/{name}");
        fs::copy(format!("assets/{name}"), out.join(name)).unwrap();
    }
    println!("cargo:rerun-if-changed=assets/provider.rc");
    fs::copy("assets/provider.rc", out.join("app.rc")).unwrap();
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(kits)
        .unwrap()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap();
    let version = rc.parent().unwrap().parent().unwrap().file_name().unwrap();
    let include = rc.ancestors().nth(4).unwrap().join("Include").join(version);
    assert!(
        Command::new(&rc)
            .arg("/I")
            .arg(include.join("um"))
            .arg("/I")
            .arg(include.join("shared"))
            .args(["/nologo", "app.rc"])
            .current_dir(&out)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg={}", out.join("app.res").display());
}
