//! Run with cargo run --example single
use serde::Deserialize;
use serde_explain::parse_record;

#[derive(Deserialize)]
struct Cart {
    quantities: Vec<u32>,
}

fn main() {
    let input = br#"{"quantities":[3, 1, -7]}"#;
    match parse_record::<Cart>(input) {
        Ok(cart) => println!("{} products", cart.quantities.len()),
        Err(error) => {
            println!("{error}");
            assert_eq!(error.pointer, "/quantities/2");
        }
    }
}
