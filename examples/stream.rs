//! Run with cargo run --example stream
use serde_explain::{Coerced, Stream};
use std::io::{self, BufReader};

fn main() -> io::Result<()> {
    let input = b"12\n\"15\"\ninvalid\n0\n20\n";
    let stats = Stream::<Coerced<u16>>::new()
        .validate_with(|n, errors| {
            if *n.as_ref() == 0 {
                errors.reject("must be positive");
            }
        })
        .json_lines(BufReader::new(&input[..]), |result| match result {
            Ok(row) => println!("Line {}: {:?}", row.index + 1, row.value),
            Err(row) => println!("Line {}: {:?}", row.index + 1, row.error.kind),
        })?;

    println!("{} of {} accepted", stats.accepted, stats.total());
    if let Some(rate) = stats.acceptance_rate() {
        println!("{:.1}% accepted", rate * 100.0);
    }
    assert_eq!(stats.syntax_errors, 1);
    assert_eq!(stats.validation_errors, 1);
    Ok(())
}
