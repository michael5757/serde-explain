//! Run with cargo run --example formats --features csv,yaml,toml
use serde::Deserialize;
use serde_explain::{formats, Diagnostic};

#[derive(Deserialize)]
struct Order {
    count: u32,
}

fn main() -> Result<(), Diagnostic> {
    let csv = formats::csv::<Order>(&b"count\n2\nbad\n"[..])?;
    let yaml = formats::yaml::<Order>("- count: 2\n- count: bad")?;
    let toml = formats::toml::<Order>("[[orders]]\ncount=2\n[[orders]]\ncount='bad'", "orders")?;
    for report in [csv, yaml, toml] {
        assert_eq!(report.valid()[0].value.count, 2);
        println!("Check {}", report.rejected()[0].error.pointer);
    }
    Ok(())
}
