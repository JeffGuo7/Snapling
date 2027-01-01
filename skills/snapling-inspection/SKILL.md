---
name: snapling-inspection
description: Create and validate local read-only spreadsheet plugins for Snapling 0.19+ using schema 2, including duplicates, missing fields, and bounded two-integer Wasm predicates. Use for .snapling table actions shared by the launcher and the assistant.
---

# Build a Snapling table inspection

Work from the Snapling repository root. Read [the contract and examples](../../examples/inspections/README.md). For schema 1 text tools use the separate snapling-plugin skill.

1. Identify the exact header names, rule, and expected row numbers using synthetic data. Do not send user workbooks to a model or commit private data. If the request requires deleting rows, editing the workbook, arbitrary scripts, network access, or multiple sheets, explain the unsupported part.
2. Copy [the order plugin](../../examples/inspections/order-check.snapling) for duplicates or missing fields. For custom integer comparisons copy [the stock plugin](../../examples/inspections/stock-check.snapling) and its [WAT source](../../examples/inspections/low-stock.wat). Give the plugin a unique dotted ID, four localized titles and descriptions, an existing icon, version and aliases. Keep action IDs stable. Limit the manifest to four actions and 32 KiB.
3. Use declarative rules where possible. For a predicate, compile the source with the SDK command below. Use its output as wasmHex. Keep WAT alongside the plugin for review. Test cases must include multiple hits, no hits, blanks, and malformed data.
4. Validate the manifest and run the examples locally. Compare exact row numbers, skipped counts and duplicate groups. Check that missing or duplicate headers produce an error. No host source edits should be needed.

```sh
cargo run --locked --manifest-path assistant/Cargo.toml --example inspect_sdk -- compile rule.wat
cargo run --locked --example check_plugins -- my-plugin.snapling
cargo run --locked --manifest-path assistant/Cargo.toml --example inspect_sdk -- my-plugin.snapling fixture.csv
```

5. Deliver the manifest, synthetic fixture, expected results and any WAT source together. Provide the menu search alias and assistant action name. For optional export copy [the runtime Skill](../../examples/inspections/SKILL.md) and substitute the exact plugin/action ID. The inspection takes empty input. Only system.save may follow and requires separate consent. This authoring guide is not the runtime Skill. Do not install, publish or overwrite an existing plugin unless requested.
