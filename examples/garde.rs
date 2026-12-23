//! Run with cargo run --example garde --features garde
use garde::Validate;
use serde::Deserialize;
use serde_explain::{from_str, Diagnostic};

#[derive(Deserialize, Validate)]
struct Product {
    #[garde(length(min = 1))]
    name: String,
    #[garde(range(min = 1))]
    price_cents: u32,
}

fn main() -> Result<(), Diagnostic> {
    let input = r#"[
        {"name": "Pen", "price_cents": 150},
        {"name": "", "price_cents": 0},
        {"name": "Ink", "price_cents": "500"}
    ]"#;
    let report = from_str::<Product>(input)?.validate();
    println!(
        "{} accepted, {} rejected",
        report.valid().len(),
        report.rejected().len()
    );
    for row in report.rejected() {
        for error in row.errors() {
            // This example uses only invented data.
            println!("{:?} {}: {}", error.kind, error.pointer, error.detail());
        }
    }
    Ok(())
}
