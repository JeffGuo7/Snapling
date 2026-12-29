//! Compact single-action desktop and stdin entry points for macOS and Linux.
//! The OS can bind --capture or --prompt to a shortcut. No idle daemon required.
mod desktop;
mod languages;
#[cfg(target_os = "linux")]
#[path = "linux.rs"]
mod native;
#[cfg(target_os = "macos")]
#[path = "macos.rs"]
mod native;
mod plugins;
mod service;

use snapling::locale::{render, t};
use snapling::{
    ocr::GrayImage,
    provider::{self, Choice},
    tools,
    translation::{self, Context},
};
use std::{
    io::{self, Read},
    path::PathBuf,
    process::Command,
};

type Result<T> = std::result::Result<T, String>;
const SETUP: &str = "请在「模型设置」选择在线服务商和模型并填写密钥。";

fn config() -> Result<PathBuf> {
    let home = std::env::var_os("HOME").ok_or("未找到用户目录")?;
    #[cfg(target_os = "linux")]
    let root = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(|| PathBuf::from(home).join(".config"))
        .join("snapling");
    #[cfg(target_os = "macos")]
    let root = PathBuf::from(home).join("Library/Application Support/Snapling");
    Ok(root.join("provider.json"))
}

fn base() -> Result<PathBuf> {
    let dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(PathBuf::from))
        .ok_or("未找到程序目录")?;
    #[cfg(target_os = "macos")]
    if dir.ends_with("Contents/MacOS") {
        return Ok(dir.with_file_name("Resources"));
    }
    Ok(dir)
}

fn translate(text: String) -> Result<String> {
    let dir = base()?;
    let context = Context {
        base: &dir,
        choice: Choice::read(&config()?),
        missing: SETUP,
        key: native::key,
    };
    let reply = translation::translate(0, Ok(text), context, || false).ok_or("已取消")?;
    reply.result
}

fn configure(args: &[String]) -> Result<()> {
    let name = args.first().ok_or(SETUP)?;
    let dir = base()?;
    if !provider::PROVIDERS.iter().any(|p| p.id == *name) {
        return Err(SETUP.into());
    }
    let models = provider::models(&dir, name);
    if models.is_empty() {
        return Err("缺少当前平台的 Pi 内核，请检查 kernel 目录。".into());
    }
    let model = args
        .get(1)
        .filter(|m| models.contains(m))
        .ok_or_else(|| {
            render(
                "请选择 kernel/models.json 中的模型。{}",
                &[&models.join(", ")],
            )
        })?
        .clone();
    if native::key(name).is_none() {
        return Err("请先将服务密钥保存到系统钥匙串。".into());
    }
    let path = config()?;
    std::fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
    Choice {
        provider: name.clone(),
        model,
        ocr: Default::default(),
    }
    .save(&path)
    .map_err(|e| e.to_string())
}

fn settings() -> Result<()> {
    let services: Vec<_> = provider::PROVIDERS.iter().map(|p| t(&p.name)).collect();
    let Some(index) = native::choose(t("选择服务商"), &services)? else {
        return Ok(());
    };
    let provider = provider::PROVIDERS[index].id.as_str();
    let mut models = provider::models(&base()?, provider);
    if models.is_empty() {
        return Err(t("缺少当前平台的 Pi 内核，请检查 kernel 目录。").into());
    }
    let preferred = Choice::preferred(&config()?, provider, &models);
    models[..=preferred].rotate_right(1);
    let labels: Vec<_> = models.iter().map(String::as_str).collect();
    let Some(model) = native::choose(t("选择模型（使用时会向服务商发送原文）"), &labels)?
    else {
        return Ok(());
    };
    if !native::store_key(provider)? {
        return Ok(());
    }
    configure(&[provider.to_string(), models[model].clone()])?;
    native::show(t("模型设置已保存。"))
}

fn about() -> Result<()> {
    use snapling::about::{Link, VERSION};
    let lang = snapling::locale::ui();
    let labels = Link::ALL.map(|link| format!("{}   ·   {}", link.label(lang), link.address()));
    let title = format!("{}   {VERSION}", t("关于轻划"));
    let Some(index) = native::choose(&title, &labels.each_ref().map(String::as_str))? else {
        return Ok(());
    };
    let link = Link::ALL[index];
    let url = link.url(lang);
    #[cfg(target_os = "macos")]
    let opener = "/usr/bin/open";
    #[cfg(target_os = "linux")]
    let opener = "xdg-open";
    if !Command::new(opener)
        .arg(&url)
        .status()
        .is_ok_and(|s| s.success())
    {
        return native::show(&format!(
            "{}\n{}",
            link.label(lang),
            if link == Link::Email {
                link.address()
            } else {
                &url
            }
        ));
    }
    Ok(())
}

fn menu() -> Result<()> {
    let mut names = tools::TOOLS
        .iter()
        .map(|tool| match tool.command {
            tools::Command::Capture => t("截图翻译"),
            _ => t(tool.name),
        })
        .collect::<Vec<_>>();
    names.extend([t("模型设置"), t("插件"), t("语言与阅读"), t("关于轻划")]);
    let Some(index) = native::choose(t("轻划"), &names)? else {
        return Ok(());
    };
    match tools::TOOLS.get(index).map(|t| t.command) {
        Some(tools::Command::Translate) => prompt(false),
        Some(tools::Command::Capture) => prompt(true),
        None if index == tools::TOOLS.len() + 1 => plugins::menu(),
        None if index == tools::TOOLS.len() + 2 => languages::menu(),
        None if index == tools::TOOLS.len() + 3 => about(),
        None => settings(),
    }
}

fn read_image(bytes: &[u8]) -> Result<String> {
    let image = GrayImage::from_png(bytes)?;
    native::recognize(&image)
}

fn prompt(capture: bool) -> Result<()> {
    if Choice::read(&config()?).is_none() {
        settings()?;
        if Choice::read(&config()?).is_none() {
            return Ok(());
        }
    }
    if capture {
        let Some(bytes) = native::capture()? else {
            return Ok(());
        };
        let text = read_image(&bytes)?;
        native::show(&translate(text)?)?;
    } else {
        let Some(text) = native::prompt(t("轻划 · 翻译"), t("输入或粘贴要翻译的文字"), t("翻译"))?
        else {
            return Ok(());
        };
        if text.trim().is_empty() {
            return Ok(());
        }
        native::show(&translate(text)?)?;
    }
    Ok(())
}

fn stdin_text() -> Result<String> {
    let mut text = String::new();
    io::stdin()
        .take(16385)
        .read_to_string(&mut text)
        .map_err(|_| "请输入有效的 UTF-8 短文本。")?;
    if text.len() > 16384 {
        return Err("内容过长，请分段输入。".into());
    }
    Ok(text)
}

fn stdin_image() -> Result<String> {
    let mut bytes = Vec::new();
    io::stdin()
        .take(70_000_001)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    read_image(&bytes)
}

fn run(args: &[String]) -> Result<()> {
    let option = args.first().map(String::as_str).unwrap_or("");
    match option {
        "--configure" => return configure(&args[1..]),
        #[cfg(target_os = "macos")]
        "--internal-view" => {
            native::webview();
            return Ok(());
        }
        "--background" => return service::serve(),
        "--capture" | "--snip" | "--home" | "--selection" | "--store" | "--plugins" | "" => {
            return desktop::launch(option);
        }
        "--prompt" => return prompt(false),
        "--assistant" => return crate::assistant::open("").map_err(String::from),
        "--about" => return about(),
        "--settings" => return settings(),
        "--languages" => return languages::menu(),
        "--install-plugin" | "--remove-plugin" | "--list-plugins" | "--run-plugin" => {
            return plugins::command(args);
        }
        "--ocr" | "--translate-image" => {
            let text = stdin_image()?;
            println!(
                "{}",
                if option == "--ocr" {
                    text
                } else {
                    translate(text)?
                }
            );
        }
        "--translate" | "--search" => {
            let text = stdin_text()?;
            if option == "--translate" {
                println!("{}", translate(text.trim().to_owned())?);
            } else {
                plugins::search(&text);
            }
        }
        "--help" => println!(
            "snapling [--home | --background | --selection | --store | --snip | --prompt | --capture | --settings | --languages | --about | --configure PROVIDER MODEL]\nstdin: --search | --translate (UTF-8), --ocr | --translate-image (PNG)\n{}",
            plugins::HELP
        ),
        _ => return Err("未知命令，请运行 snapling --help".into()),
    }
    Ok(())
}

pub fn main() {
    languages::init();
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if let Err(error) = run(&args) {
        let error = t(&error);
        if args.is_empty()
            || matches!(
                args[0].as_str(),
                "--home"
                    | "--selection"
                    | "--store"
                    | "--snip"
                    | "--prompt"
                    | "--capture"
                    | "--settings"
                    | "--languages"
                    | "--plugins"
                    | "--assistant"
                    | "--about"
            )
        {
            let _ = native::show(error);
        }
        eprintln!("{error}");
        std::process::exit(1);
    }
}

// Tools with no stdout image mode need a private path for a single capture.
pub(super) fn capture_file(program: &str, args: &[&str]) -> Result<Option<Vec<u8>>> {
    use std::{fs, os::unix::fs::DirBuilderExt};
    struct Temporary(PathBuf);
    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.0.join("selection.png"));
            let _ = fs::remove_dir(&self.0);
        }
    }
    let path = std::env::temp_dir().join(format!(
        "snapling-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos()
    ));
    fs::DirBuilder::new()
        .mode(0o700)
        .create(&path)
        .map_err(|e| e.to_string())?;
    let temp = Temporary(path);
    let file = temp.0.join("selection.png");
    let status = Command::new(program)
        .args(args)
        .arg(&file)
        .status()
        .map_err(|_| "未找到系统截图工具。")?;
    if !status.success() || !file.is_file() {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    fs::File::open(file)
        .and_then(|f| f.take(70_000_001).read_to_end(&mut bytes))
        .map_err(|e| e.to_string())?;
    Ok(Some(bytes))
}

#[cfg(target_os = "linux")]
pub(super) fn read_secret(program: &str, args: &[&str]) -> Option<String> {
    let output = Command::new(program).args(args).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let key = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!key.is_empty()).then_some(key)
}
