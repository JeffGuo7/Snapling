//! Stable menu order and atomic layout snapshots, shared by all desktop hosts.
use super::{Action, TOOLS};
use crate::plugins::Catalog;
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub fn save(path: &Path, data: &[u8]) -> io::Result<()> {
    let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = file.write_all(data);
    drop(file);
    if let Err(e) = result.and_then(|_| fs::rename(&tmp, path)) {
        let _ = fs::remove_file(tmp);
        return Err(e);
    }
    Ok(())
}
pub fn id(c: &Catalog, a: Action) -> &str {
    match a {
        Action::Tool(i) => TOOLS[i].id,
        Action::Plugin(i) => &c.entries[i].id,
        Action::Manage => "tools",
        Action::Library => "library",
        _ => "",
    }
}

pub fn load(path: &Path) -> (bool, Vec<String>) {
    if path.metadata().is_ok_and(|m| m.len() <= 8192)
        && let Ok(data) = fs::read(path)
        && let Ok(state) = serde_json::from_slice(&data)
    {
        return state;
    }
    Default::default()
}
pub fn arrange(order: &[String], c: &Catalog, results: &mut Vec<Action>) {
    results.extend([Action::Manage, Action::Library]);
    if !order.is_empty() {
        results.sort_by_key(|&a| {
            order
                .iter()
                .position(|v| v == id(c, a))
                .unwrap_or(usize::MAX)
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_survives_missing_ids_and_new_plugins() {
        let c = Catalog::default();
        let mut rows = vec![Action::Tool(0), Action::Tool(1), Action::Plugin(0)];
        arrange(
            &["library".into(), "missing.id".into(), "capture".into()],
            &c,
            &mut rows,
        );
        let ids = rows.iter().map(|&a| id(&c, a)).collect::<Vec<_>>();
        assert_eq!(
            ids,
            [
                "library",
                "capture",
                "translate",
                "system.calculator",
                "tools"
            ]
        );
    }
}
