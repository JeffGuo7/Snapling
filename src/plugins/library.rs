//! Read-only discovery data. Only the strict plugin parser can authorize a capability.
use super::*;
use std::collections::HashSet;

pub const INDEX_LIMIT: usize = 512 * 1024;
pub fn version(s: &str) -> Option<[u32; 3]> {
    let mut fields = s.split('.');
    let mut out = [0; 3];
    for n in &mut out {
        let field = fields.next()?;
        *n = field.parse().ok()?;
        if n.to_string() != field {
            return None;
        }
    }
    fields.next().is_none().then_some(out)
}

#[derive(Clone, Debug)]
pub struct Listing {
    raw: Value,
    digest: [u8; 32],
    words: String,
    pub bytes: usize,
    pub icon: Icon,
    pub compatible: bool,
}

#[derive(PartialEq, Eq, Debug)]
pub enum Status {
    Install,
    Update,
    Open,
    Incompatible,
}

impl Listing {
    pub fn field(&self, k: &str) -> &str {
        self.raw[k].as_str().unwrap_or_default()
    }
    pub fn id(&self) -> &str {
        self.field("id")
    }
    pub fn localized(&self, key: &str) -> &str {
        self.raw["locales"][crate::locale::ui().tag()][key]
            .as_str()
            .unwrap_or_else(|| self.field(key))
    }
    pub fn status(&self, c: &Catalog) -> Status {
        if let Some(i) = c.find(self.id()) {
            if version(&c.entries[i].version) >= version(self.field("version")) {
                return Status::Open;
            }
            if self.compatible {
                return Status::Update;
            }
        }
        if self.compatible {
            Status::Install
        } else {
            Status::Incompatible
        }
    }
    pub fn matches(&self, q: &str) -> bool {
        q.split_whitespace().all(|term| self.words.contains(term))
    }
    pub fn visible(&self, tab: u8, catalog: &Catalog, query: &str) -> bool {
        self.matches(query)
            && match tab {
                1 => !matches!(self.field("mode"), "prompt" | "lan-transfer" | "actions"),
                2 => self.field("mode") == "prompt",
                3 => self.status(catalog) == Status::Update,
                4 => catalog.find(self.id()).is_some(),
                _ => true,
            }
    }
    pub fn scope(&self) -> &'static str {
        match self.field("mode") {
            "prompt" => "AI",
            "actions" => "组合操作",
            "lan-transfer" => "局域网",
            _ => "本机",
        }
    }
    pub fn verify(&self, bytes: &[u8], digest: [u8; 32]) -> Option<Plugin> {
        if !self.compatible || self.bytes != bytes.len() || self.digest != digest {
            return None;
        }
        let mut p = Plugin::parse(bytes).ok()?;
        let raw = p.raw.as_ref()?;
        if [
            "id",
            "version",
            "name",
            "description",
            "icon",
            "locales",
            "aliases",
        ]
        .iter()
        .any(|&k| raw[k] != self.raw[k])
        {
            return None;
        }
        let mode = match p.kind {
            Kind::Model(_) => "prompt",
            Kind::Local(_) => "steps",
            Kind::Actions(_) => "actions",
            _ => raw["capability"].as_str()?,
        };
        if mode == "actions" && version(self.field("minVersion"))? < version("0.19.0")? {
            return None;
        }
        if mode != self.field("mode") {
            return None;
        }
        // Explicit pinning is independent of installing. Catalog::add preserves pins on update.
        p.pinned = false;
        Some(p)
    }
}

pub fn parse(bytes: &[u8]) -> Option<Vec<Listing>> {
    if bytes.len() > INDEX_LIMIT {
        return None;
    }
    let mut value: Value = manifest::decode_index(bytes).ok()?;
    if value["schema"] != 1 {
        return None;
    }
    let items = value["plugins"].as_array_mut()?;
    if items.is_empty() || items.len() > 512 {
        return None;
    }
    let mut seen = HashSet::new();
    let mut listings = Vec::new();
    for raw in items.drain(..) {
        let id = raw["id"].as_str()?;
        let group = raw["group"].as_str()?;
        let digest = raw["sha256"].as_str()?;
        let bytes = usize::try_from(raw["bytes"].as_u64()?).ok()?;
        let min = version(raw["minVersion"].as_str()?)?;
        version(raw["version"].as_str()?)?;
        if !valid_id(id)
            || !seen.insert(id.to_owned())
            || !matches!(group, "official" | "community")
            || raw["file"] != format!("plugins/{group}/{id}/{id}.snapling")
            || !(1..=LIMIT as usize).contains(&bytes)
            || digest.len() != 64
            || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        {
            return None;
        }
        let mut hash = [0; 32];
        for (i, byte) in hash.iter_mut().enumerate() {
            *byte = u8::from_str_radix(&digest[2 * i..2 * i + 2], 16).ok()?;
        }
        let mut words = id.to_owned();
        for x in std::iter::once(&raw).chain(
            raw["locales"]
                .as_object()
                .into_iter()
                .flat_map(|m| m.values()),
        ) {
            for k in ["name", "description"] {
                words.push(' ');
                words.push_str(&label(&x[k], 256).ok()?);
            }
        }
        for alias in raw["aliases"].as_array()? {
            words.push(' ');
            words.push_str(&label(alias, 64).ok()?);
        }
        for key in ["author", "mode", "icon", "license"] {
            words.push(' ');
            words.push_str(&label(&raw[key], 128).ok()?);
        }
        let icon =
            Icon::Plugin(101 + ICONS.iter().position(|v| raw["icon"] == *v).unwrap_or(5) as u16);
        listings.push(Listing {
            digest: hash,
            raw,
            words: words.to_lowercase(),
            icon,
            bytes,
            compatible: min <= version(env!("CARGO_PKG_VERSION"))?,
        });
    }
    // Dedicated windows first, stable within each section unless an explicit rank is supplied.
    listings.sort_by_key(|i| {
        (
            i.raw["order"].as_u64().unwrap_or(u64::MAX),
            matches!(i.field("mode"), "prompt" | "steps"),
        )
    });
    Some(listings)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn data() -> (Value, Vec<u8>) {
        let manifest = json!({"schema":1,"id":"demo.trim","name":"Trim line","version":"1.10.0",
        "aliases":["trimline"],"description":"Trim spaces","icon":"text","steps":["trim"]});
        let bytes = manifest.to_string().into_bytes();
        let mut row = manifest;
        for (key, value) in json!({"file":"plugins/community/demo.trim/demo.trim.snapling",
            "group":"community","mode":"steps","author":"Demo","license":"MIT",
            "minVersion":"0.11.0","sha256":"00".repeat(32),"bytes":bytes.len()})
        .as_object()
        .unwrap()
        {
            row[key] = value.clone();
        }
        (json!({"schema":1,"plugins":[row]}), bytes)
    }
    #[test]
    fn action_listings_bind_mode_and_require_a_compatible_host() {
        let (mut index, _) = data();
        let row = &mut index["plugins"][0];
        let mut manifest = row.clone();
        for key in [
            "file",
            "group",
            "mode",
            "author",
            "license",
            "minVersion",
            "bytes",
            "sha256",
            "steps",
        ] {
            manifest.as_object_mut().unwrap().remove(key);
        }
        manifest["schema"] = json!(2);
        manifest["actions"] = json!([{"id":"format","name":"Trim spaces","steps":["trim"]}]);
        let bytes = manifest.to_string().into_bytes();
        row["bytes"] = json!(bytes.len());
        let verify =
            |v: &Value| parse(v.to_string().as_bytes()).unwrap()[0].verify(&bytes, [0; 32]);
        assert!(verify(&index).is_none());
        index["plugins"][0]["mode"] = json!("actions");
        assert!(verify(&index).is_none());
        index["plugins"][0]["minVersion"] = json!("0.19.0");
        assert!(verify(&index).is_some());
    }
    #[test]
    fn multilingual_search_combines_fields_and_filters() {
        let (mut data, _) = data();
        data["plugins"][0]["locales"] = json!({"ja-JP":{"name":"整形","description":"空白"}});
        let row = parse(data.to_string().as_bytes()).unwrap().remove(0);
        let catalog = Catalog::default();
        assert!(row.visible(1, &catalog, "空白  trimline  demo"));
        assert!(row.matches("mit spaces"));
        assert!(!row.matches("spaces missing"));
        for tab in 2..=4 {
            assert!(!row.visible(tab, &catalog, ""));
        }
    }
    #[test]
    fn validate_paths_duplicates_and_versions() {
        let (data, _) = data();
        let parse_one = |v: &Value| parse(v.to_string().as_bytes());
        for (key, val) in [
            ("file", json!("https://example.com/p.snapling")),
            ("id", json!("../evil")),
            ("bytes", json!(32769)),
            ("group", json!("other")),
            ("minVersion", json!("0.x")),
            ("version", json!("1.01.0")),
            ("author", json!("\n")),
            ("sha256", json!("1".repeat(63))),
        ] {
            let mut invalid = data.clone();
            invalid["plugins"][0][key] = val;
            assert!(parse_one(&invalid).is_none(), "{key}");
        }
        let mut duplicate = data.clone();
        duplicate["plugins"]
            .as_array_mut()
            .unwrap()
            .push(data["plugins"][0].clone());
        assert!(parse_one(&duplicate).is_none());
        let bytes = data
            .to_string()
            .replace("\"license\":", "\"license\":\"a\",\"license\":");
        assert!(parse(bytes.as_bytes()).is_none());
    }
    #[test]
    fn compatibility_hash_and_no_downgrade() {
        let (mut data, bytes) = data();
        let listing = |v: &Value| parse(v.to_string().as_bytes()).unwrap().remove(0);
        let row = listing(&data);
        let mut c = Catalog::default();
        assert_eq!(row.status(&c), Status::Install);
        assert!(row.verify(&bytes, [1; 32]).is_none());
        let mut p = row.verify(&bytes, [0; 32]).unwrap();
        assert!(!p.pinned);
        p.version = "1.9.0".into();
        p.pinned = true;
        c.entries.push(p);
        assert_eq!(row.status(&c), Status::Update);
        let next = c
            .prepare_import(vec![row.verify(&bytes, [0; 32]).unwrap()])
            .unwrap();
        assert!(next.entries.last().unwrap().pinned);
        assert_eq!(row.status(&next), Status::Open);
        data["plugins"][0]["version"] = json!("1.8.0");
        assert_eq!(listing(&data).status(&c), Status::Open);
        assert!(listing(&data).verify(&bytes, [0; 32]).is_none());
        data["plugins"][0]["minVersion"] = json!("999.0.0");
        let future = listing(&data);
        assert_eq!(future.status(&Catalog::default()), Status::Incompatible);
        assert!(future.verify(&bytes, [0; 32]).is_none());
    }
}
