//! Local-only entry points. No keychain, model or network code is reachable
//! from these commands. System OCR consumes a PNG on stdin or a GUI selection.
use super::{Result, config, native, read_image, stdin_image, stdin_text};
use snapling::locale::{render, t};
use snapling::{
    plugins::{Catalog, Change, Kind, Plugin, builtins},
    tools::{self, Action, Search},
};
use std::path::{Path, PathBuf};

pub const HELP: &str = "snapling --plugins | --list-plugins | --install-plugin FILE.snapling [--replace]
snapling --remove-plugin ID | --run-plugin ID
Use UTF-8 text on stdin or PNG for system.extract. system.notes reads on empty stdin, writes one line, clears with --clear.
Use the desktop window for interactive plugins. --run-plugin also opens installed, signed components.";
const INTERACTIVE: &str = "请在轻划窗口中打开此插件。";
const MISSING: &str = "找不到该插件。使用 --list-plugins 查看插件 ID。";

fn path() -> Result<PathBuf> {
    Ok(config()?.with_file_name("plugins.json"))
}

fn available(p: &Plugin) -> bool {
    !matches!(
        p.kind,
        Kind::Picker | Kind::Model(_) | Kind::LanTransfer | Kind::Inventory | Kind::Window(_)
    )
}

fn local(file: &Path) -> Result<Plugin> {
    Plugin::open(file)
}

fn install(catalog: &mut Catalog, path: &Path, plugin: Plugin, replace: bool) -> Result<()> {
    if !replace && catalog.find(&plugin.id).is_some() {
        return Err("该插件 ID 已安装。如需更新，请显式添加 --replace。".into());
    }
    catalog.change(path, Change::Install(Box::new(plugin)))
}

fn matches<'a>(catalog: &'a Catalog, text: &str) -> Vec<&'a str> {
    let mut list = Search::default();
    catalog.search(&mut list, text, false);
    list.results
        .into_iter()
        .filter_map(|hit| match hit {
            Action::Tool(i) => Some(t(tools::TOOLS[i].name)),
            Action::Plugin(i) => Some(catalog.entries[i].display_name()),
            _ => None,
        })
        .collect()
}

pub fn search(text: &str) {
    // A missing HOME or a damaged user file must not disable built-in search.
    let catalog = path()
        .and_then(|p| Catalog::load(&p))
        .unwrap_or_else(|err| {
            eprintln!("{}", t(&err));
            Catalog::default()
        });
    for name in matches(&catalog, text) {
        println!("{name}");
    }
}

fn run(plugin: &Plugin, path: &Path) -> Result<String> {
    match plugin.kind {
        Kind::Component => {
            snapling::plugins::component::launch(plugin, path)?;
            Ok(String::new())
        }
        Kind::Picker => Err(MISSING.into()),
        Kind::Model(_) | Kind::LanTransfer | Kind::Inventory | Kind::Window(_) => {
            Err(INTERACTIVE.into())
        }
        Kind::Extract => stdin_image(),
        Kind::Notes => {
            let text = stdin_text()?;
            let text = text
                .strip_suffix("\r\n")
                .or_else(|| text.strip_suffix('\n'))
                .unwrap_or(&text);
            if text.is_empty() {
                builtins::read_note(path)
            } else {
                builtins::note(path, text)
            }
        }
        _ => plugin.transform(&stdin_text()?),
    }
}

pub fn command(args: &[String]) -> Result<()> {
    let path = path()?;
    let mut catalog = Catalog::load(&path)?;
    let args = args.iter().map(String::as_str).collect::<Vec<_>>();
    match args.as_slice() {
        ["--install-plugin", file] | ["--install-plugin", file, "--replace"] => {
            let plugin = local(Path::new(file))?;
            let id = plugin.id.clone();
            if args.len() == 3 || catalog.find(&id).is_none() {
                snapling::plugins::component::adjacent(&plugin, Path::new(file), &path)?;
            }
            install(&mut catalog, &path, plugin, args.len() == 3)?;
            println!("{id}");
        }
        ["--remove-plugin", id] => {
            let index = catalog.find(id).ok_or(MISSING)?;
            catalog.change(&path, Change::Remove(index))?;
            println!("{id}");
        }
        ["--list-plugins"] => {
            for p in &catalog.entries {
                let status = p.permission();
                println!("{}\t{}\t{}\t{}", p.id, p.display_name(), p.version, status);
            }
        }
        ["--run-plugin", "system.notes", "--clear"] => {
            builtins::note(&path.with_file_name("note.txt"), "")?;
        }
        ["--run-plugin", id] => {
            let p = &catalog.entries[catalog.find(id).ok_or(MISSING)?];
            println!("{}", run(p, &path.with_file_name("note.txt"))?);
        }
        _ => return Err(HELP.into()),
    }
    Ok(())
}

fn open(plugin: &Plugin, note: &Path) -> Result<()> {
    match plugin.kind {
        Kind::Component => snapling::plugins::component::launch(plugin, note)?,
        Kind::Extract => {
            if let Some(image) = native::capture()? {
                native::show(&read_image(&image)?)?;
            }
        }
        Kind::Notes => match native::choose(
            t("本地速记"),
            &[t("查看便笺"), t("覆盖便笺…"), t("清空便笺…")],
        )? {
            Some(0) => {
                let value = builtins::read_note(note)?;
                native::show(if value.is_empty() {
                    t("暂无便笺。")
                } else {
                    &value
                })?;
            }
            Some(1) => {
                if let Some(value) =
                    native::prompt(t("覆盖本地便笺"), t("输入一行文字，留空不修改"), t("保存"))?
                    && !value.trim().is_empty()
                {
                    builtins::note(note, &value)?;
                }
            }
            Some(2) if native::choose(t("清空本地便笺？"), &[t("取消"), t("清空")])? == Some(1) =>
            {
                builtins::note(note, "")?;
            }
            _ => (),
        },
        Kind::Model(_) | Kind::LanTransfer | Kind::Inventory | Kind::Window(_) => {
            return Err(INTERACTIVE.into());
        }
        Kind::Picker => return Err(MISSING.into()),
        _ => {
            if let Some(text) = native::prompt(plugin.display_name(), plugin.summary(), t("运行"))?
            {
                native::show(&plugin.transform(&text)?)?;
            }
        }
    }
    Ok(())
}

fn choose(title: &str, names: &[String]) -> Result<Option<usize>> {
    native::choose(title, &names.iter().map(String::as_str).collect::<Vec<_>>())
}

pub fn menu() -> Result<()> {
    let path = path()?;
    let mut catalog = Catalog::load(&path)?;
    let items: Vec<_> = catalog.entries.iter().filter(|p| available(p)).collect();
    // Prefix external labels so a plugin name cannot become a Zenity switch
    // or be confused with a host action.
    let mut names: Vec<_> = items
        .iter()
        .map(|p| {
            if p.system() {
                p.display_name().to_owned()
            } else {
                render("自定义 · {}", &[p.display_name()])
            }
        })
        .collect();
    names.push(t("导入插件…").into());
    if catalog.entries.iter().any(|p| !p.system()) {
        names.push(t("移除插件…").into())
    }
    let Some(i) = choose(t("插件"), &names)? else {
        return Ok(());
    };
    if let Some(p) = items.get(i) {
        return open(p, &path.with_file_name("note.txt"));
    }
    if i == items.len() {
        let Some(file) = native::plugin_file()? else {
            return Ok(());
        };
        let plugin = local(&file)?;
        if !available(&plugin) {
            return Err(INTERACTIVE.into());
        }
        let replace = catalog.find(&plugin.id).is_some();
        if replace
            && native::choose(
                &render("替换已安装的 {}？", &[&plugin.id]),
                &[t("取消"), t("替换")],
            )? != Some(1)
        {
            return Ok(());
        }
        let id = plugin.id.clone();
        if matches!(plugin.kind, Kind::Component)
            && native::choose(
                snapling::plugins::component::notice(&plugin),
                &[t("取消"), t("安装")],
            )? != Some(1)
        {
            return Ok(());
        }
        snapling::plugins::component::adjacent(&plugin, &file, &path)?;
        install(&mut catalog, &path, plugin, replace)?;
        let installed = &catalog.entries[catalog.find(&id).ok_or(MISSING)?];
        if native::choose(
            &render("已导入「{}」", &[installed.display_name()]),
            &[t("立即使用"), t("完成")],
        )? == Some(0)
        {
            open(installed, &path.with_file_name("note.txt"))?;
        }
        Ok(())
    } else {
        let custom: Vec<_> = catalog
            .entries
            .iter()
            .enumerate()
            .filter(|(_, p)| !p.system())
            .collect();
        let names = custom
            .iter()
            .map(|(_, p)| format!("{} · {}", p.id, p.display_name()))
            .collect::<Vec<_>>();
        if let Some(index) = choose(t("选择要移除的插件"), &names)? {
            let (index, p) = custom[index];
            if native::choose(&render("移除 {}？", &[&p.id]), &[t("取消"), t("移除")])? == Some(1)
            {
                catalog.change(&path, Change::Remove(index))?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn local_search_and_explicit_updates() {
        let root = std::env::current_exe()
            .unwrap()
            .with_file_name(format!("snapling-unix-plugins-{}", std::process::id()));
        let path = root.join("plugins.json");
        let mut catalog = Catalog::load(&path).unwrap();
        assert!(matches(&catalog, "jt").contains(&"截图"));
        assert!(matches(&catalog, "calc").contains(&"计算器"));
        assert!(!matches(&catalog, "picker").is_empty());
        assert!(!root.exists());
        let asset = |name: &str| {
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("skills/snapling-plugin/assets")
                .join(name)
        };
        let model = asset("polish.snapling");
        assert!(local(&model).is_ok());
        let transfer = asset("lan-transfer.snapling");
        assert!(local(&transfer).is_ok());
        let plugin = local(&asset("slug.snapling")).unwrap();
        install(&mut catalog, &path, plugin.clone(), false).unwrap();
        let before = fs::read(&path).unwrap();
        assert_eq!(matches(&catalog, "SLUG"), [plugin.name.as_str()]);
        assert!(
            install(&mut catalog, &path, plugin.clone(), false)
                .unwrap_err()
                .contains("--replace")
        );
        assert_eq!(fs::read(&path).unwrap(), before);
        install(&mut catalog, &path, plugin, true).unwrap();
        // Simulate an existing Windows model plugin in a copied catalog.
        catalog.entries.push(Plugin::open(&model).unwrap());
        assert!(!matches(&catalog, "polish").is_empty());
        let model = catalog.entries.last().unwrap();
        assert_eq!(run(model, &root.join("note.txt")).unwrap_err(), INTERACTIVE);
        catalog.entries.push(Plugin::open(&transfer).unwrap());
        assert!(!matches(&catalog, "lan").is_empty());
        let transfer = catalog.entries.last().unwrap();
        assert_eq!(
            run(transfer, &root.join("note.txt")).unwrap_err(),
            INTERACTIVE
        );
        fs::remove_file(path).unwrap();
        fs::remove_file(root.join("plugins.lock")).unwrap();
        fs::remove_dir(root).unwrap();
    }
}
