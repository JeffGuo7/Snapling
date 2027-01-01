use super::*;
const SLUG: &[u8] = include_bytes!("../../skills/snapling-plugin/assets/slug.snapling");
const POLISH: &[u8] = include_bytes!("../../skills/snapling-plugin/assets/polish.snapling");
const PRETTY: &[u8] = include_bytes!("../../skills/snapling-plugin/assets/json.snapling");
const LAN: &[u8] = include_bytes!("../../skills/snapling-plugin/assets/lan-transfer.snapling");

const STOCK: &[u8] = include_bytes!("../../skills/snapling-plugin/assets/inventory.snapling");

#[test]
fn inventory_is_a_fixed_host_capability() {
    let plugin = Plugin::parse(STOCK).unwrap();
    assert!(matches!(plugin.kind, Kind::Inventory));
    assert!(matches!(plugin.icon, Icon::Plugin(118)));
    assert!(plugin.permission().contains("库存核对"));
    assert!(plugin.transform("text").is_err());
    let mut catalog = Catalog::default();
    let idx = catalog.add(plugin).unwrap();
    let mut search = Search::default();
    for query in ["SKU", "库存", "盘点", "库存核对"] {
        catalog.search(&mut search, query, false);
        assert_eq!(search.current(), Action::Plugin(idx));
    }
    for (key, value) in [
        ("steps", json!(["trim"])),
        ("prompt", json!("anything")),
        ("example", json!({"input":"a","output":"a"})),
        ("capability", json!("open-url")),
        ("capability", json!({"name":"inventory-check"})),
        ("capability", Value::Null),
        ("url", json!("https://example.org")),
        ("command", json!("run")),
        ("args", json!([])),
        ("sheet", json!("Products")),
        ("path", json!("./file")),
    ] {
        let mut raw: Value = serde_json::from_slice(STOCK).unwrap();
        raw[key] = value;
        // Enforce the same restrictions on import and when reloading a catalog.
        assert!(Plugin::from_value(raw.clone(), true).is_err(), "{key}");
        assert!(Plugin::from_value(raw, false).is_err(), "{key}");
    }
}

#[test]
fn lan_transfer_is_a_fixed_host_capability() {
    let plugin = Plugin::parse(LAN).unwrap();
    assert!(matches!(plugin.kind, Kind::LanTransfer));
    assert!(matches!(plugin.icon, Icon::Plugin(111)));
    assert!(plugin.permission().contains("局域网传文件"));
    assert!(plugin.transform("text").is_err());
    let mut catalog = Catalog::default();
    let idx = catalog.add(plugin).unwrap();
    let mut search = Search::default();
    for query in ["LAN", "局域网", "传文件", "局域网快传"] {
        catalog.search(&mut search, query, false);
        assert_eq!(search.current(), Action::Plugin(idx));
    }
    for (key, value) in [
        ("steps", json!(["trim"])),
        ("prompt", json!("anything")),
        ("example", json!({"input":"a","output":"a"})),
        ("capability", json!("open-url")),
        ("capability", json!({"name":"lan-transfer"})),
        ("capability", Value::Null),
        ("url", json!("https://example.org")),
        ("command", json!("run")),
        ("args", json!([])),
        ("path", json!("./file")),
    ] {
        let mut raw: Value = serde_json::from_slice(LAN).unwrap();
        raw[key] = value;
        // Enforce the same restrictions on import and when reloading a catalog.
        assert!(Plugin::from_value(raw.clone(), true).is_err(), "{key}");
        assert!(Plugin::from_value(raw, false).is_err(), "{key}");
    }
}

#[test]
fn samples_and_execution_boundaries() {
    let sample = Plugin::parse(include_bytes!(
        "../../skills/snapling-plugin/assets/new-product-title.snapling"
    ))
    .unwrap();
    assert_eq!(sample.transform("new  hat").unwrap(), "【新品】 NEW HAT");
    let slug = Plugin::parse(SLUG).unwrap();
    assert_eq!(
        slug.transform("中文   Home 2026").unwrap(),
        "中文-home-2026"
    );
    assert!(Plugin::parse(PRETTY).unwrap().transform("invalid").is_err());
    assert!(
        Plugin::parse(POLISH)
            .unwrap()
            .transform("never send")
            .is_err()
    );
    for (steps, text, expect) in [
        (json!(["url_encode", "url_decode"]), "a b+中文", "a b+中文"),
        (
            json!(["upper","nospace",{"op":"template","value":"({input})"}]),
            "a 1",
            "(A1)",
        ),
        (json!(["reverse", "count"]), "A🐇", "2"),
    ] {
        let mut raw: Value = serde_json::from_slice(SLUG).unwrap();
        raw.as_object_mut().unwrap().remove("example");
        raw["steps"] = steps;
        assert_eq!(
            Plugin::from_value(raw, true)
                .unwrap()
                .transform(text)
                .unwrap(),
            expect
        );
    }
}
#[test]
fn reject_invalid_or_active_content() {
    for data in [
        br#"{"name":"a","name":"b"}"#.as_slice(),
        br#"{"steps":[{"op":"replace","op":"template"}]}"#.as_slice(),
    ] {
        assert!(manifest::decode(data).is_err());
    }
    for (field, value) in [
        ("path", json!("./file")),
        ("command", json!("any")),
        ("steps", json!(["unknown"])),
        ("schema", json!(2)),
        ("name", json!("退出")),
        ("name", json!("截图翻译")),
        ("id", json!("system.test")),
        ("id", json!("../bad")),
        ("aliases", json!(["SLUG", "slug"])),
        ("version", json!("0")),
        ("icon", json!("file")),
        ("name", json!("a\u{202e}bc")),
        ("prompt", json!("not both")),
        ("steps", json!(["trim"])),
    ] {
        let mut raw: Value = serde_json::from_slice(SLUG).unwrap();
        raw[field] = value;
        assert!(
            Plugin::parse(&serde_json::to_vec(&raw).unwrap()).is_err(),
            "{field}"
        );
    }
    assert!(Plugin::parse(&vec![b' '; LIMIT as usize + 1]).is_err());
    assert!(pipeline::transform(&[pipeline::Step::Decode], "%00").is_err());
    assert!(
        pipeline::transform(
            &[pipeline::Step::Replace("a".into(), "a".repeat(256))],
            &"a".repeat(4096)
        )
        .is_err()
    );
}
fn scratch(label: &str) -> std::path::PathBuf {
    Path::new("target").join(format!(
        "snapling-catalog-{label}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ))
}

#[test]
fn catalog_excludes_active_writers_but_releases_despite_duplicate_handles() {
    let dir = scratch("lock");
    fs::create_dir_all(&dir).unwrap();
    let file = dir.join("plugins.json");
    let first = CatalogLock::acquire(&file).unwrap();
    // A second handle can outlive the write, for example across fork/exec.
    let duplicate = first.0.try_clone().unwrap();
    let mut catalog = Catalog::default();
    assert!(catalog.change(&file, Change::Pin(0)).is_err());
    assert!(!file.exists() && !catalog.entries[0].pinned);
    drop(first);
    catalog.change(&file, Change::Pin(0)).unwrap();
    assert!(Catalog::load(&file).unwrap().entries[0].pinned);
    drop(duplicate);
    fs::remove_file(dir.join("plugins.lock")).unwrap();
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn install_pin_update_search_and_remove() {
    let dir = scratch("lifecycle");
    let file = dir.join("plugins.json");
    let mut lib = Catalog::load(&file).unwrap();
    let mut stale = lib.clone();
    let mut s = Search::default();
    lib.search(&mut s, "", false);
    assert_eq!(s.results.len(), 2);
    lib.search(&mut s, "calc", false);
    assert_eq!(s.current(), Action::Plugin(0));
    lib.change(
        &file,
        Change::Install(Box::new(Plugin::parse(SLUG).unwrap())),
    )
    .unwrap();
    assert!(stale.change(&file, Change::Pin(1)).is_err());
    assert!(lib.change(&file, Change::Remove(0)).is_err());
    lib = Catalog::load(&file).unwrap();
    let idx = lib.find("example.slug").unwrap();
    lib.search(&mut s, "", false);
    assert_eq!(s.results.len(), 3);
    lib.change(&file, Change::Pin(idx)).unwrap();
    lib.change(&file, Change::Pin(0)).unwrap();
    let mut raw: Value = serde_json::from_slice(SLUG).unwrap();
    raw["id"] = json!("second.slug");
    assert!(
        lib.add(Plugin::from_value(raw.clone(), true).unwrap())
            .is_err()
    );
    raw["id"] = json!("example.slug");
    raw["version"] = json!("1.2.0");
    lib.change(
        &file,
        Change::Install(Box::new(Plugin::from_value(raw, true).unwrap())),
    )
    .unwrap();
    lib = Catalog::load(&file).unwrap();
    assert_eq!(lib.entries[idx].version, "1.2.0");
    assert!(!lib.entries[idx].pinned);
    assert!(lib.entries[0].pinned);
    lib.search(&mut s, "SLUG", false);
    assert_eq!(s.results, [Action::Plugin(idx), Action::TranslateText]);
    lib.change(&file, Change::Remove(idx)).unwrap();
    assert!(Catalog::load(&file).unwrap().find("example.slug").is_none());
    fs::write(&file, b"bad").unwrap();
    assert!(lib.change(&file, Change::Pin(0)).is_err());
    assert_eq!(fs::read(&file).unwrap(), b"bad");
    fs::remove_file(file).unwrap();
    fs::remove_file(dir.join("plugins.lock")).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn scopes_do_not_let_descriptions_intercept_regular_translation() {
    let mut lib = Catalog::default();
    let mut s = Search::default();
    let slug = Plugin::parse(SLUG).unwrap();
    let description = slug.description.clone();
    let idx = lib.add(slug).unwrap();
    lib.search_scoped(&mut s, "", Some(Filter::Imported));
    assert_eq!(s.results, [Action::Plugin(idx)]);
    lib.search_scoped(&mut s, "", Some(Filter::Home));
    assert_eq!(
        s.results,
        [Action::Tool(0), Action::Tool(1), Action::Plugin(idx)]
    );
    lib.search_scoped(&mut s, "", Some(Filter::BuiltIn));
    assert_eq!(s.results.len(), 7);
    lib.entries[idx].pinned = false;
    lib.search_scoped(&mut s, "slug", Some(Filter::Home));
    assert!(s.results.is_empty());
    for q in [&description[..], "EXAMPLE.SLUG"] {
        lib.search_scoped(&mut s, q, Some(Filter::Imported));
        assert_eq!(s.results, [Action::Plugin(idx)]);
        lib.search(&mut s, q, false);
        assert_eq!(s.results, [Action::TranslateText]);
    }
}

#[test]
fn bulk_install_is_atomic_and_export_only_contains_the_manifest() {
    let lib = Catalog::default();
    let a = Plugin::parse(SLUG).unwrap();
    let b = Plugin::parse(POLISH).unwrap();
    assert!(
        lib.prepare_import(vec![a.clone(), b.clone(), a.clone()])
            .is_err()
    );
    let merged = lib.prepare_import(vec![a.clone(), b]).unwrap();
    assert_eq!(lib.entries.len(), 5);
    assert_eq!(merged.entries.len(), 7);
    assert!(lib.entries[0].manifest().is_err());
    let mut roundtrip = Plugin::parse(&merged.entries[5].manifest().unwrap()).unwrap();
    roundtrip.pinned = false;
    assert_eq!(roundtrip.compare(&a), Difference::Same);
    for (old, new, diff) in [
        ("1.9.1", "1.10.0", Difference::Newer),
        ("2.0.0", "1.11.0", Difference::Older),
        ("1.1.1", "1.1.1", Difference::Modified),
    ] {
        let mut a = a.clone();
        a.version = old.into();
        let mut b = a.clone();
        b.raw.as_mut().unwrap()["name"] = json!("新名称");
        b.version = new.into();
        assert_eq!(b.compare(&a), diff);
    }
}

#[test]
fn localized_plugin_labels_are_searchable_but_never_executable() {
    let mut manifest: Value = serde_json::from_slice(SLUG).unwrap();
    let copy = json!({"name":"スラッグ作成","description":"英語の見出しを変換"});
    manifest["locales"] = json!({"ja-JP":copy});
    let plugin = Plugin::from_value(manifest.clone(), true).unwrap();
    assert_eq!(plugin.transform("Hello Test").unwrap(), "hello-test");
    assert_eq!(plugin.display_name(), plugin.name);
    let mut catalog = Catalog::default();
    let id = catalog.add(plugin).unwrap();
    let mut search = Search::default();
    catalog.search(&mut search, "スラッグ作成", false);
    assert_eq!(search.current(), Action::Plugin(id));
    catalog.search(&mut search, "見出し", true);
    assert_eq!(search.current(), Action::Plugin(id));
    for bad in [
        json!({}),
        json!({"xy":copy}),
        json!({"ja-JP":{"name":"bad"}}),
        json!({"ko-KR":{"name":"번역","description":"test"}}),
        json!({"zh-CN":{"name":"测试","description":"本地","prompt":"never"}}),
    ] {
        manifest["locales"] = bad;
        assert!(Plugin::from_value(manifest.clone(), true).is_err());
    }
}

#[test]
fn legacy_catalog_survives_translated_builtin_names_and_aliases() {
    let mut raw: Value = serde_json::from_slice(SLUG).unwrap();
    raw.as_object_mut().unwrap().remove("locales");
    raw["aliases"] = json!(["번역", "電卓", "language", "color picker"]);
    let old = Plugin::from_value(raw.clone(), false).unwrap();
    let mut catalog = Catalog::default();
    let idx = catalog.add(old).unwrap();
    let mut results = Search::default();
    for alias in ["번역", "電卓", "language", "color picker"] {
        catalog.search(&mut results, alias, false);
        assert_eq!(results.current(), Action::Plugin(idx));
    }
    raw["locales"] = json!({"ja-JP":{"name":"旧プラグイン","description":"テスト"}});
    assert!(Plugin::from_value(raw, true).is_err());
}

#[test]
fn one_manifest_registers_multiple_table_checks_without_shadowing_existing_tools() {
    let bytes = include_bytes!("../../examples/inspections/order-check.snapling");
    let p = Plugin::parse(bytes).unwrap();
    let Kind::Actions(ops) = &p.kind else {
        panic!()
    };
    assert_eq!(ops.len(), 3);
    assert!(p.direct_action("订单商品查重"));
    assert!(p.direct_action("FIND DUPLICATE ORDERS"));
    assert!(!p.direct_action("ordercheck"));
    let cat = Catalog::default()
        .prepare_import(vec![p.clone(), Plugin::parse(SLUG).unwrap()])
        .unwrap();
    let index = cat.find(&p.id).unwrap();
    for op in ops {
        for title in op.names() {
            let mut search = Search::default();
            cat.search(&mut search, title, false);
            assert_eq!(search.current(), Action::Plugin(index));
        }
    }
    let mut other: Value = serde_json::from_slice(bytes).unwrap();
    for (key, v) in [
        ("schema", json!(1)),
        ("actions", json!([])),
        ("id", json!("skill.foo")),
        ("steps", json!(["trim"])),
        ("capability", json!("voiceover")),
        ("prompt", json!("unexpected")),
        ("path", json!("x")),
    ] {
        let mut raw = other.clone();
        raw[key] = v;
        assert!(
            Plugin::parse(&serde_json::to_vec(&raw).unwrap()).is_err(),
            "{key}"
        );
    }
    for (key, v) in [
        ("id", json!("orders")),
        ("name", json!("订单查重")),
        ("rule", json!("script")),
        ("id", json!("a/b")),
        ("columns", json!([])),
        ("columns", json!(["x", "x"])),
        ("wasmHex", json!("0061736d01000000")),
        ("exec", json!("bad")),
    ] {
        let mut raw = other.clone();
        raw["actions"][1][key] = v;
        assert!(
            Plugin::parse(&serde_json::to_vec(&raw).unwrap()).is_err(),
            "{key}"
        );
    }
    other["actions"][0]["name"] = json!("slug");
    assert!(
        Catalog::default()
            .prepare_import(vec![
                Plugin::parse(SLUG).unwrap(),
                Plugin::parse(&serde_json::to_vec(&other).unwrap()).unwrap()
            ])
            .is_err()
    );
}

#[test]
fn mixed_actions_require_one_handler_and_no_external_launch_fields() {
    let mut raw: Value =
        serde_json::from_str(include_str!("../../examples/actions/codes.snapling")).unwrap();
    let mut sample: Value =
        serde_json::from_str(include_str!("../../examples/actions/media-lab.snapling")).unwrap();
    let valid = |v: &Value| Plugin::parse(&serde_json::to_vec(v).unwrap()).is_ok();
    raw["actions"]
        .as_array_mut()
        .unwrap()
        .push(sample["actions"][0].take());
    assert!(valid(&raw));
    for (i, name, value) in [
        (0, "steps", json!([])),
        (0, "media", json!("wav-info")),
        (0, "exec", json!("program")),
        (1, "input", json!("path")),
        (1, "workflow", json!(["mcp.server"])),
        (1, "workflow", json!(["a/b/c"])),
        (2, "workflow", json!(["skill.user"])),
        (3, "media", json!("external")),
        (3, "path", json!("input.png")),
        (3, "steps", json!(["trim"])),
    ] {
        let mut bad = raw.clone();
        bad["actions"][i][name] = value;
        assert!(!valid(&bad), "{i} {name}");
    }
}
