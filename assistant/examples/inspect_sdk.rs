//! Offline authoring utility. Never installs plugins or writes source data.
use snapling::plugins::{Kind, Plugin};
use snapling_assistant::{
    book::read_file,
    inspect::{Report, Request, serve},
};
use std::{env, path::Path};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.len() == 2 && args[0] == "compile" {
        let module = wat::parse_file(&args[1])?;
        snapling_assistant::inspect::validate_predicate(&module)?;
        for byte in module {
            print!("{byte:02x}")
        }
        println!();
        return Ok(());
    }
    if args.len() != 2 {
        return Err("Expected compile RULE.wat or PLUGIN.snapling DATA.{csv,tsv,xlsx}".into());
    }
    let p = Plugin::open(Path::new(&args[0]))?;
    let Kind::Actions(ops) = p.kind else {
        return Err("Expected a schema 2 table plugin".into());
    };
    let path = Path::new(&args[1]);
    let bytes = read_file(path, snapling::inventory::MAX_BYTES)?;
    let ext = path
        .extension()
        .and_then(|x| x.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if !matches!(ext.as_str(), "xlsx" | "csv" | "tsv") {
        return Err("Unsupported file type".into());
    }
    for op in ops {
        let op = op.table().ok_or("Expected table operations")?;
        let req = Request::new(1, &op, ext == "xlsx");
        let mut packet = serde_json::to_vec(&req)?;
        packet.push(b'\n');
        let mut out = vec![];
        let input = std::io::Read::chain(&packet[..], &bytes[..]);
        serve(input, &mut out)?;
        let report: Report = req.accept(serde_json::from_slice(&out)?)?;
        println!("{} {}", op.id, serde_json::to_string(&report)?);
    }
    Ok(())
}
