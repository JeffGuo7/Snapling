use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=../assets/snapling.ico");
    println!("cargo:rerun-if-changed=mac/Info.plist");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && env::var_os("CARGO_FEATURE_DESKTOP").is_some()
    {
        // The standalone developer binary has no enclosing app bundle.
        // Keep each flag separate for project paths containing a comma.
        let plist =
            PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("mac/Info.plist");
        for part in [
            "-sectcreate",
            "__TEXT",
            "__info_plist",
            plist.to_str().unwrap(),
        ] {
            println!("cargo:rustc-link-arg-bin=snapling-assistant=-Xlinker");
            println!("cargo:rustc-link-arg-bin=snapling-assistant={part}");
        }
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::copy("../assets/snapling.ico", out.join("app.ico")).unwrap();
    fs::write(out.join("assistant.rc"), "1 ICON \"app.ico\"\n").unwrap();
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(kits)
        .unwrap()
        .flatten()
        .map(|e| e.path().join("x64/rc.exe"))
        .filter(|p| p.is_file())
        .max()
        .unwrap();
    assert!(
        Command::new(rc)
            .args(["/nologo", "/fo", "app.res", "assistant.rc"])
            .current_dir(&out)
            .status()
            .unwrap()
            .success()
    );
    println!(
        "cargo:rustc-link-arg-bin=snapling-assistant={}",
        out.join("app.res").display()
    );
    println!("cargo:rustc-link-arg-bin=snapling-assistant=/MANIFEST:EMBED");
    println!(
        r#"cargo:rustc-link-arg-bin=snapling-assistant=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"#
    );
}
