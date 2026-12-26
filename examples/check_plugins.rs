//! Validate a batch against the real host without writing a plugin store.
//! Pass individual .snapling files. No model, network or desktop is used.
use snapling::{
    locale::{LANGUAGES, Preferences},
    plugins::{Catalog, Difference, Plugin},
    tools::{Action, Search},
};
use std::{env, path::PathBuf};

fn check(files: &[PathBuf]) -> Result<(), String> {
    let plugins: Vec<_> = files
        .iter()
        .map(|file| Plugin::open(file).map_err(|e| format!("{}: {e}", file.display())))
        .collect::<Result<_, _>>()?;
    let catalog = Catalog::default().prepare_import(plugins)?;
    for (index, plugin) in catalog
        .entries
        .iter()
        .enumerate()
        .filter(|(_, p)| !p.system())
    {
        let exported = Plugin::parse(&plugin.manifest()?)?;
        if exported.compare(plugin) != Difference::Same {
            return Err(format!("{}: export differs from import", plugin.id));
        }
        for language in LANGUAGES {
            Preferences {
                ui: Some(language),
                ..Default::default()
            }
            .apply();
            let mut results = Search::default();
            catalog.search(&mut results, plugin.display_name(), true);
            if !results.results.contains(&Action::Plugin(index)) || plugin.summary().is_empty() {
                return Err(format!(
                    "{}: missing {} labels or search match",
                    plugin.id,
                    language.tag()
                ));
            }
        }
    }
    println!(
        "Validated {} plugins in memory, including examples, export and search in four languages.",
        files.len()
    );
    Ok(())
}

fn main() {
    let files = env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    if files.is_empty() {
        eprintln!("Usage: cargo run --example check_plugins -- FILE.snapling [FILE.snapling ...]");
        std::process::exit(2);
    }
    if let Err(error) = check(&files) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
