//! Run with cargo run --example conversion
use serde::Deserialize;
use serde_explain::{from_str, Coerced, Diagnostic};

#[derive(Deserialize)]
struct Product {
    id: u32,
    price_cents: Coerced<u32>,
    #[serde(deserialize_with = "serde_explain::coerce")]
    active: bool,
}

fn main() -> Result<(), Diagnostic> {
    let input = r#"[
        {"id":1,"price_cents":250,"active":true},
        {"id":2,"price_cents":"400","active":"true"},
        {"id":"3","price_cents":"150","active":true},
        {"id":4,"price_cents":"0","active":true},
        {"id":5,"price_cents":"2.50","active":false}
    ]"#;
    let report = from_str::<Product>(input)?.validate_with(|product, errors| {
        if product.active && *product.price_cents.as_ref() == 0 {
            errors.field("price_cents", "active products must have a positive price");
        }
    });
    for row in report.valid() {
        println!(
            "Product {}: {:?} cents",
            row.value.id, row.value.price_cents
        );
    }
    for row in report.rejected() {
        println!("{:?} {}", row.error.kind, row.error.pointer);
    }
    Ok(())
}
