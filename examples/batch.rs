//! Run with cargo run --example batch
use serde::Deserialize;
use serde_explain::{from_str, Diagnostic};

#[derive(Deserialize)]
struct Product<'a> {
    name: &'a str,
    price_cents: u32,
}

fn main() -> Result<(), Diagnostic> {
    let input = r#"[
        {"name": "Keyboard", "price_cents": 6900},
        {"name": "Mouse",    "price_cents": "2500"},
        {"name": "Cable",    "price_cents": 800},
        {"name": "Monitor"}
    ]"#;
    let report = from_str::<Product>(input)?;
    println!(
        "{} accepted out of {}",
        report.valid().len(),
        report.total()
    );
    for row in report.valid() {
        println!(
            "#{}: {} ({} cents)",
            row.index, row.value.name, row.value.price_cents
        );
    }

    // Print full messages only because this example uses known, public data.
    for row in report.rejected() {
        println!("{}: {}", row.error.pointer, row.error.detail());
    }
    Ok(())
}
