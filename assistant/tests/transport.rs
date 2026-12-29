//! Permission-free interop check, separate from credential lookup. Uses a
//! private copy of a Snapling runtime, fake provider key and in-process fetch
//! fixture on the synthetic request only. Never reads user preferences.
use snapling::provider::{self, Choice};
use snapling_assistant::{book::Book, planner, session::Session};
use std::{fs, path::PathBuf};

#[test]
#[ignore = "requires SNAPLING_QA_KERNEL pointing to a built first-party kernel directory"]
fn packaged_pi_with_fake_transport() {
    let source = PathBuf::from(std::env::var_os("SNAPLING_QA_KERNEL").unwrap());
    let base = tempfile::tempdir().unwrap();
    let stage = base.path().join("kernel");
    fs::create_dir(&stage).unwrap();
    let node = format!("node{}", std::env::consts::EXE_SUFFIX);
    for name in [&*node, "models.json"] {
        fs::copy(source.join(name), stage.join(name)).unwrap();
    }
    fs::copy(source.join("pi.cjs"), stage.join("bundle.cjs")).unwrap();
    fs::write(stage.join("pi.cjs"),r#"
globalThis.fetch = async (url, request) => {
  const assert = require('node:assert/strict');
  const body=JSON.parse(request.body);
  assert.equal(new Headers(request.headers).get('authorization'),'Bearer offline-placeholder');
  assert.equal(request.redirect,'error');
  assert.equal(body.messages.length,2);
  assert.equal(body.messages[0].role,'system');
  assert.equal(body.messages[1].role,'user');
  assert(!request.body.includes('PRIVATE-SKU-1'));
  assert(!request.body.includes('LOCAL-ONLY.xlsx'));
  assert(!request.body.includes('offline-placeholder'));
  const data=JSON.parse(body.messages[1].content);
  assert.deepEqual(data.headers,['商品','单价','数量']);
  assert.equal(data.instruction,'计算金额');
  const content=JSON.stringify({steps:[{op:'calculate',column:'金额',expression:'[单价]*[数量]'}]});
  const stream='data: '+JSON.stringify({id:'offline',choices:[{index:0,delta:{content},finish_reason:'stop'}]})+'\n\ndata: [DONE]\n\n';
  return new Response(stream,{headers:{'content-type':'text/event-stream'}});
};
require('./bundle.cjs');
"#).unwrap();
    for (provider, model) in [
        ("deepseek", "deepseek-flash"),
        ("opencode-go", "deepseek-v4.1-flash"),
    ] {
        let mut s = Session::default();
        let mut b = Book::text("商品\t单价\t数量\nPRIVATE-SKU-1\t39.9\t2").unwrap();
        b.name = "LOCAL-ONLY.xlsx".into();
        s.load(b);
        let input = planner::payload(&s, "计算金额").unwrap();
        let chosen = Choice {
            provider: provider.into(),
            model: model.into(),
            ocr: Default::default(),
        };
        let raw = provider::plugin(
            base.path(),
            &chosen,
            "offline-placeholder".into(),
            planner::CONTRACT,
            &input,
            || false,
        )
        .unwrap();
        let plan = planner::decode(&raw, &s).unwrap();
        s.perform(s.revision, &plan, &|| false).unwrap();
        let grid = s.document().unwrap().grid();
        assert_eq!(grid.text(&grid.draft, 1, 3), "79.8");
    }
    // A Pi reply can arrive just before its process releases the copied
    // executable on Windows. Make fixture cleanup observable and bounded.
    #[cfg(windows)]
    for _ in 0..80 {
        if fs::remove_file(stage.join(&node)).is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(25));
    }
    base.close().expect("dispose only the private test runtime");
}
