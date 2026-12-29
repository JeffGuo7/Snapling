//! Pure operators only. There is no WASI linker, filesystem, clock, process,
//! network, shared memory, start function or persistent state between rows.
use super::Result;
use wasmi::{Config, EnforcedLimits, Engine, Linker, Module, Store, TypedFunc};
use wasmparser::{Encoding, Parser, Payload};

const INVALID: &str = "pluginFormat";
const TRAP: &str = "pluginTrap";
const FUEL: u64 = 4_000;
const TOTAL: u64 = 4_000_000;

pub struct Operator {
    store: Store<()>,
    run: TypedFunc<(i64, i64), i64>,
    remaining: u64,
}

impl Operator {
    pub fn load(bytes: &[u8]) -> Result<Self> {
        if bytes.len() > 16_384 {
            return Err(INVALID);
        }
        // Parse an allowlist of sections before the validating interpreter.
        // Data, imports, even an unexported mutable global are disallowed.
        for entry in Parser::new(0).parse_all(bytes) {
            match entry.map_err(|_| INVALID)? {
                Payload::Version {
                    encoding: Encoding::Module,
                    ..
                }
                | Payload::CustomSection(_)
                | Payload::CodeSectionStart { .. }
                | Payload::End(_) => (),
                Payload::FunctionSection(f) if f.count() <= 32 => (),
                Payload::TypeSection(t) if t.count() <= 32 => (),
                Payload::ExportSection(e) if e.count() == 1 => (),
                Payload::CodeSectionEntry(f) => {
                    let mut count = 0u32;
                    for local in f.get_locals_reader().map_err(|_| INVALID)? {
                        count = count.saturating_add(local.map_err(|_| INVALID)?.0);
                        if count > 64 {
                            return Err(INVALID);
                        }
                    }
                }
                _ => return Err(INVALID),
            }
        }
        let mut config = Config::default();
        config
            .consume_fuel(true)
            .floats(false)
            .set_max_recursion_depth(32)
            .set_min_stack_height(1024)
            .set_max_stack_height(32 * 1024)
            .enforced_limits(EnforcedLimits::strict());
        let engine = Engine::new(&config);
        let module = Module::new(&engine, bytes).map_err(|_| INVALID)?;
        let mut store = Store::new(&engine, ());
        let instance = Linker::new(&engine)
            .instantiate_and_start(&mut store, &module)
            .map_err(|_| INVALID)?;
        let run = instance
            .get_typed_func::<(i64, i64), i64>(&store, "calculate")
            .map_err(|_| INVALID)?;
        Ok(Self {
            store,
            run,
            remaining: TOTAL,
        })
    }

    // Values are signed ten-thousandths. No floating point or host pointers.
    pub fn apply(&mut self, a: i64, b: i64) -> Result<i64> {
        let budget = FUEL.min(self.remaining);
        self.store.set_fuel(budget).map_err(|_| TRAP)?;
        let result = self.run.call(&mut self.store, (a, b)).map_err(|_| TRAP);
        let left = self.store.get_fuel().map_err(|_| TRAP)?;
        self.remaining = self
            .remaining
            .saturating_sub(budget.saturating_sub(left).max(1));
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn program(body: &str, parts: &str) -> Vec<u8> {
        wat::parse_str(format!(
            r#"(module {parts} (func (export "calculate") (param i64 i64) (result i64) {body}))"#
        ))
        .unwrap()
    }
    #[test]
    fn executes_a_pure_operator_offline() {
        let mut f = Operator::load(&program("local.get 0 local.get 1 i64.sub", "")).unwrap();
        assert_eq!(f.apply(120000, 24000), Ok(96000));
        assert_eq!(f.apply(-800, 200), Ok(-1000));
    }
    #[test]
    fn rejects_imports_state_and_start() {
        for part in [
            r#"(import "wasi_snapshot_preview1" "fd_read" (func))"#,
            "(memory 1)",
            "(table 1 funcref)",
            "(global (mut i64) (i64.const 42))",
            "(func $boot) (start $boot)",
        ] {
            assert!(Operator::load(&program("i64.const 0", part)).is_err());
        }
        assert!(Operator::load(&program("f32.const 1 drop i64.const 3", "")).is_err());
        assert!(Operator::load(&[0; 16385]).is_err());
        assert!(Operator::load(&[1, 2, 3]).is_err());
    }
    #[test]
    fn bounds_infinite_loop_recursive_calls_and_errors() {
        for body in [
            "(loop br 0) i64.const 0",
            "local.get 0 local.get 1 call 0",
            "i64.const 4 i64.const 0 i64.div_s",
        ] {
            let mut f = Operator::load(&program(body, "")).unwrap();
            assert_eq!(f.apply(1, 1), Err(TRAP));
        }
    }
}
