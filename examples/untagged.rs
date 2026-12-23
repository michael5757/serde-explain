//! Run with cargo run --example untagged
use serde::Deserialize;
use serde_explain::{from_slice_with, untagged, Diagnostic};

#[derive(Deserialize)]
struct Card {
    last_four: String,
}

#[derive(Deserialize)]
struct Transfer {
    bank_id: u32,
}

enum Payment {
    Card(Card),
    Transfer(Transfer),
}

fn payment(bytes: &[u8]) -> Result<Payment, Diagnostic> {
    untagged(bytes, "Card", Payment::Card)
        .or_variant("Transfer", Payment::Transfer)
        .finish()
}

fn main() -> Result<(), Diagnostic> {
    let input = br#"[
        {"last_four":"1234"},
        {"last_four":false,"bank_id":"unknown"},
        {"bank_id":8}
    ]"#;
    let report = from_slice_with(input, payment)?;
    for row in report.valid() {
        match &row.value {
            Payment::Card(card) => println!("Card ending in {}", card.last_four),
            Payment::Transfer(transfer) => println!("Bank {}", transfer.bank_id),
        }
    }
    for row in report.rejected() {
        for issue in row.errors() {
            // Only show details here because the fixture is synthetic.
            let name = issue.variant.unwrap_or("Payment");
            println!("{name} at {}: {}", issue.pointer, issue.detail());
        }
    }
    let stats = report.statistics();
    assert_eq!(stats.rejected(), 1);
    assert_eq!(stats.diagnostics, 2);
    Ok(())
}
