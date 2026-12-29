use std::{env, fs, path::PathBuf, process::Command};
fn messages() {
    println!("cargo:rerun-if-changed=locales/ui.tsv");
    let mut table = std::collections::BTreeMap::new();
    for (i, line) in include_str!("locales/ui.tsv").lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let cells: Vec<_> = line
            .split('\t')
            .map(|c| c.replace("\\n", "\n").replace("\\t", "\t"))
            .collect();
        assert_eq!(cells.len(), 4, "Expected four locales on line {}", i + 1);
        for cell in &cells {
            assert!(
                !cell.trim().is_empty() && !cell.contains('\0'),
                "Missing or invalid string on line {}",
                i + 1
            );
            assert_eq!(
                cell.matches("{}").count(),
                cells[0].matches("{}").count(),
                "Placeholder mismatch on line {}",
                i + 1
            );
        }
        assert!(
            table
                .insert(cells[0].clone(), format!("{:?}", &cells[1..]))
                .is_none(),
            "Duplicate on line {}",
            i + 1
        );
    }
    let mut output = String::from("static MESSAGES:&[(&str,[&str;3])]=&[\n");
    for (k, v) in table {
        output.push_str(&format!("({k:?},{v}),\n"));
    }
    output.push_str("];\n");
    fs::write(
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("messages.rs"),
        output,
    )
    .unwrap();
}

#[path = "src/plugins/icons.rs"]
mod icons;
fn desktop_icons() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=assets/brands.txt");
    let mut source = String::from("&[\n");
    let mut add = |kind: &str, name: &str, keys: &str| {
        let path = format!("assets/{kind}/{name}.ico");
        println!("cargo:rerun-if-changed={path}");
        let bytes = std::fs::read(&path).unwrap();
        let frame = bytes[6..]
            .as_chunks::<16>()
            .0
            .iter()
            .take(bytes[4] as usize)
            .min_by_key(|entry| entry[0].abs_diff(64))
            .unwrap();
        let start = u32::from_le_bytes(frame[12..16].try_into().unwrap()) as usize;
        let len = u32::from_le_bytes(frame[8..12].try_into().unwrap()) as usize;
        let data = &bytes[start..start + len];
        assert!(data.starts_with(b"\x89PNG"), "{path}");
        let file = out.join(format!("{kind}-{name}.png"));
        std::fs::write(&file, data).unwrap();
        for key in keys.split_whitespace() {
            source.push_str(&format!("({key:?},include_bytes!({file:?}) as &[u8]),\n"));
        }
    };
    println!("cargo:rerun-if-changed=src/plugins/icons.rs");
    for (i, name) in icons::ICONS.iter().enumerate() {
        add("plugins", name, &(i + 101).to_string());
    }
    for line in std::fs::read_to_string("assets/brands.txt")
        .unwrap()
        .lines()
    {
        let (name, keys) = line.split_once(' ').unwrap();
        add("brands", name, keys);
    }
    source.push(']');
    std::fs::write(out.join("desktop-icons.rs"), source).unwrap();
}

fn main() {
    messages();
    println!("cargo:rerun-if-changed=build.rs");
    let target = env::var("CARGO_CFG_TARGET_OS").unwrap();
    if matches!(target.as_str(), "linux" | "macos") {
        desktop_icons()
    }
    if target == "macos" {
        println!("cargo:rerun-if-changed=src/platform/unix/vision.m");
        println!("cargo:rerun-if-changed=src/platform/unix/window.m");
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
            // Pull the Cocoa bridge in only when native entry points are referenced.
            // An unconditional object file also reaches unrelated setup examples.
            let out = object.parent().unwrap();
            let archive = out.join("libsnapling_vision.a");
            assert!(
                Command::new("xcrun")
                    .args(["ar", "crs"])
                    .arg(&archive)
                    .arg(&object)
                    .status()
                    .unwrap()
                    .success()
            );
            println!("cargo:rustc-link-search=native={}", out.display());
            println!("cargo:rustc-link-lib=static=snapling_vision");
            println!("cargo:rustc-link-lib=objc");
            for framework in [
                "Foundation",
                "AppKit",
                "CoreGraphics",
                "Security",
                "Vision",
                "WebKit",
                "ApplicationServices",
                "Carbon",
            ] {
                println!("cargo:rustc-link-lib=framework={framework}");
            }
        }
    }
    if target != "windows" {
        return;
    }
    // Native edit cue banners and themed scrollbars without a UI dependency.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bin=snapling=/MANIFEST:EMBED");
        println!(
            r#"cargo:rustc-link-arg-bin=snapling=/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'"#
        );
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in [
        "snapling.ico",
        "translate.ico",
        "capture.ico",
        "snapling.manifest",
    ] {
        println!("cargo:rerun-if-changed=assets/{name}");
        fs::copy(format!("assets/{name}"), out.join(name)).unwrap();
    }
    println!("cargo:rerun-if-changed=assets/plugins");
    let icons = out.join("plugins");
    fs::create_dir_all(&icons).unwrap();
    for entry in fs::read_dir("assets/plugins").unwrap() {
        let entry = entry.unwrap();
        if entry.path().extension().is_some_and(|ext| ext == "ico") {
            fs::copy(entry.path(), icons.join(entry.file_name())).unwrap();
        }
    }
    println!("cargo:rerun-if-changed=assets/provider.rc");
    let mut rc_source = fs::read_to_string("assets/provider.rc").unwrap();
    println!("cargo:rerun-if-changed=assets/brands.txt");
    for (i, line) in include_str!("assets/brands.txt").lines().enumerate() {
        let slug = line.split_whitespace().next().unwrap();
        let name = format!("brand-{slug}.ico");
        let path = format!("assets/brands/{slug}.ico");
        println!("cargo:rerun-if-changed={path}");
        fs::copy(path, out.join(&name)).unwrap();
        rc_source.push_str(&format!("\n{} ICON \"{name}\"\n", 10 + i));
    }
    fs::write(out.join("app.rc"), rc_source).unwrap();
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
    // MSVC already embeds the Common Controls dependency. Merge the DPI
    // settings with that manifest instead of adding a second resource #1.
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!(
            "cargo:rustc-link-arg-bin=snapling=/MANIFESTINPUT:{}",
            out.join("snapling.manifest").display()
        );
    }
    // The setup entry point has its own icon, manifest and version resource.
    println!(
        "cargo:rustc-link-arg-bin=snapling={}",
        out.join("app.res").display()
    );
}
