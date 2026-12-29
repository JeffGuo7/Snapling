//! Keep the copyable examples in the guides executable as the grammar evolves.
use snapling_assistant::{book::Book, registry::Contribution, session::Session};
const README: &str = include_str!("../README.md");
const EXTENSIONS: &str = include_str!("../EXTENSIONS.md");

#[test]
fn each_quick_start_example_works_in_its_own_language() {
    for (lang, tag) in snapling_assistant::intent::LANGUAGES.iter().enumerate() {
        let line = README
            .lines()
            .find(|s| s.starts_with(&format!("| `{tag}` |")))
            .unwrap();
        let columns = line.split('`').collect::<Vec<_>>();
        let mut s = Session::default();
        s.language = lang;
        s.load(Book::sample(lang).unwrap());
        for command in [columns[3], columns[5]] {
            let result = s.turn(s.revision, command, None, &|| false);
            assert!(result.is_ok(), "{tag} {command} {result:?}");
        }
        let g = s.document().unwrap().grid();
        assert_eq!(g.text(&g.draft, 1, 5), "87.8", "{tag}");
        assert!(s.document().unwrap().export_linked().is_ok());
    }
}

#[test]
fn walkthrough_skill_is_a_real_self_contained_extension() {
    let skill = EXTENSIONS
        .split_once("````markdown\n")
        .unwrap()
        .1
        .split_once("\n````")
        .unwrap()
        .0;
    let mut s = Session::default();
    s.load(Book::sample(0).unwrap());
    s.registry
        .add(Contribution::decode(skill).unwrap())
        .unwrap();
    s.turn(s.revision, "运行清理商品名并计算小计", None, &|| false)
        .unwrap();
    let g = s.document().unwrap().grid();
    assert_eq!(g.text(&g.draft, 1, 5), "79.8");
    s.turn(
        s.revision,
        "把订单号为 SL-401 的数量改成三件",
        None,
        &|| false,
    )
    .unwrap();
    let g = s.document().unwrap().grid();
    assert_eq!(g.text(&g.draft, 1, 5), "119.7");
}

#[test]
fn reference_skill_in_the_guide_requires_local_review() {
    let raw = EXTENSIONS
        .split("````markdown\n")
        .nth(2)
        .unwrap()
        .split_once("\n````")
        .unwrap()
        .0;
    let mut s = Session::default();
    s.load(Book::lookup_example(0).unwrap().0);
    s.registry.add(Contribution::decode(raw).unwrap()).unwrap();
    let response = s
        .turn(s.revision, "运行匹配商品信息", None, &|| false)
        .unwrap();
    assert_eq!(response["lookup"]["fill"], 7);
    assert_eq!(response["lookup"]["deferred"], 5);
    assert!(!s.unsaved());
    s.confirm_lookup(s.revision, &|| false).unwrap();
    assert_eq!(s.document().unwrap().changed(), 7);
}

#[test]
fn all_four_lookup_prompts_match_the_practice_files() {
    for lang in 0..4 {
        let (b, prompt) = Book::lookup_example(lang).unwrap();
        assert!(README.contains(prompt));
        let mut s = Session::default();
        s.language = lang;
        s.load(b);
        let result = s.turn(s.revision, prompt, None, &|| false).unwrap();
        assert_eq!(result["lookup"]["fill"], 7);
    }
}
