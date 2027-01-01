//! A user-selected SKILL.md is data. We never execute sibling scripts, read
//! referenced files, or let a skill request credentials or install another one.
use serde::Deserialize;
use snapling_assistant::{Result, book::read_file};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};
const BAD: &str = "skillError";
#[derive(Debug, Clone, PartialEq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub body: String,
    pub steps: Vec<String>,
    source: Option<PathBuf>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recipe {
    steps: Vec<String>,
}
impl Skill {
    pub fn parse(md: &str) -> Result<Self> {
        if md.len() > 32768
            || md
                .chars()
                .any(|c| c.is_control() && !matches!(c, '\t' | '\r' | '\n'))
        {
            return Err(BAD);
        }
        let text = md.trim_start_matches('\u{feff}').replace("\r\n", "\n");
        let (header, body) = text
            .strip_prefix("---\n")
            .and_then(|s| s.split_once("\n---\n"))
            .ok_or(BAD)?;
        let field = |key: &str| -> Result<String> {
            let mut it = header.lines().filter_map(|line| line.strip_prefix(key));
            let raw = it.next().ok_or(BAD)?.trim();
            if it.next().is_some() || raw.is_empty() {
                return Err(BAD);
            }
            let value = if matches!(raw, "|" | ">" | "|-" | ">-") {
                header
                    .lines()
                    .skip_while(|l| !l.starts_with(key))
                    .skip(1)
                    .take_while(|l| l.starts_with(' '))
                    .map(str::trim)
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                raw.trim_matches(['\'', '"']).into()
            };
            if value.trim().is_empty() {
                return Err(BAD);
            }
            Ok(value)
        };
        let name = field("name:")?;
        let description = field("description:")?;
        if name.len() > 64
            || name.starts_with('-')
            || name.ends_with('-')
            || name.contains("--")
            || !name
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            || description.chars().count() > 1024
            || body.trim().is_empty()
        {
            return Err(BAD);
        }
        let mut steps = vec![];
        if let Some((_, start)) = body.split_once("\x60\x60\x60snapling\n") {
            let (data, tail) = start.split_once("\n\x60\x60\x60").ok_or(BAD)?;
            if tail.contains("\x60\x60\x60snapling") {
                return Err(BAD);
            }
            steps = serde_json::from_str::<Recipe>(data).map_err(|_| BAD)?.steps;
            if !(1..=4).contains(&steps.len())
                || steps.iter().any(|id| {
                    id.len() > 120
                        || id.starts_with("skill.")
                        || !id
                            .bytes()
                            .all(|b| b.is_ascii_alphanumeric() || b"._-/".contains(&b))
                })
            {
                return Err(BAD);
            }
        } else if body.trim().chars().count() > 2048 {
            return Err("tooBig");
        }
        Ok(Self {
            name,
            description,
            body: body.trim().to_owned(),
            steps,
            source: None,
        })
    }
    pub fn check(&self) -> Result<()> {
        if let Some(p) = &self.source
            && Self::load(p).as_ref() != Ok(self)
        {
            return Err("stale");
        }
        Ok(())
    }
    fn load(path: &Path) -> Result<Self> {
        let body = read_file(path, 32768).map_err(|_| BAD)?;
        let mut skill = Self::parse(std::str::from_utf8(&body).map_err(|_| BAD)?)?;
        skill.source = Some(path.into());
        Ok(skill)
    }
    pub fn id(&self) -> String {
        format!("skill.{}", self.name)
    }
}
fn dir() -> Result<PathBuf> {
    Ok(dirs::data_local_dir()
        .ok_or(BAD)?
        .join("Snapling")
        .join("skills"))
}
pub fn installed() -> Result<Vec<Skill>> {
    let path = dir()?;
    if !path.exists() {
        return Ok(vec![]);
    }
    if !path.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(BAD);
    }
    let mut out = Vec::new();
    for f in fs::read_dir(&path).map_err(|_| BAD)?.take(128).flatten() {
        let p = f.path();
        let Ok(skill) = Skill::load(&p) else { continue };
        if p == path.join(format!("{}.md", skill.name)) {
            out.push(skill)
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}
pub fn pick() -> Result<String> {
    let p = rfd::FileDialog::new()
        .add_filter("SKILL.md", &["md"])
        .pick_file()
        .ok_or("cancelled")?;
    String::from_utf8(read_file(&p, 32768).map_err(|_| BAD)?).map_err(|_| BAD)
}
pub fn install(md: &str) -> Result<()> {
    let path = dir()?;
    fs::create_dir_all(&path).map_err(|_| BAD)?;
    write(&path, md)
}
fn write(folder: &Path, md: &str) -> Result<()> {
    if !folder.symlink_metadata().is_ok_and(|m| m.is_dir()) {
        return Err(BAD);
    }
    let skill = Skill::parse(md)?;
    let file = folder.join(format!("{}.md", skill.name));
    let mut tmp = tempfile::NamedTempFile::new_in(folder).map_err(|_| BAD)?;
    tmp.write_all(md.as_bytes()).map_err(|_| BAD)?;
    tmp.persist_noclobber(file).map_err(|_| "exists")?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn data_only() {
        let doc = include_str!("../../examples/clean-notes/SKILL.md");
        let tmp = tempfile::tempdir().unwrap();
        write(tmp.path(), doc).unwrap();
        assert_eq!(write(tmp.path(), doc), Err("exists"));
        let p = tmp.path().join("clean-notes.md");
        let skill = Skill::load(&p).unwrap();
        assert_eq!(skill.steps, ["system.read", "system.clean", "system.save"]);
        assert!(Skill::parse(&doc.replace("clean-notes", "../file")).is_err());
        assert!(Skill::parse(&doc.replace("system.read", "skill.loop")).is_err());
        fs::write(p, doc.replace("system.read", "system.files")).unwrap();
        assert_eq!(skill.check(), Err("stale"));
    }
}
