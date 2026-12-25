use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets/snapling.ico");
    fs::copy("assets/snapling.ico", out.join("app.ico")).unwrap();
    fs::write(out.join("app.rc"), "1 ICON \"app.ico\"\n").unwrap();
    let kits = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join("Windows Kits/10/bin");
    let rc = fs::read_dir(kits)
        .unwrap()
        .flatten()
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|p| p.exists())
        .max()
        .unwrap();
    assert!(
        Command::new(rc)
            .args(["/nologo", "app.rc"])
            .current_dir(&out)
            .status()
            .unwrap()
            .success()
    );
    println!("cargo:rustc-link-arg={}", out.join("app.res").display());
}
