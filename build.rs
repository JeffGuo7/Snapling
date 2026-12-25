use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets/snapling.ico");
    fs::copy("assets/snapling.ico", out.join("app.ico")).unwrap();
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
