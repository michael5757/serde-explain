//! Run with cargo run --example retry
use serde_explain::{Coerced, Diagnostic, RetryBatch};

fn main() -> Result<(), Diagnostic> {
    let job = RetryBatch::<u16>::from_slice(br#"[1,"2","three",4]"#)?;
    println!("Rejected on first pass: {}", job.report().rejected().len());
    let result = job
        .retry_with(|index, raw| {
            println!("Retrying row {index}");
            Coerced::<u16>::parse(raw).map(Coerced::into_inner)
        })
        .into_report();
    assert_eq!(result.valid()[1].index, 1);
    assert_eq!(result.rejected()[0].index, 2);
    println!("Accepted after retry: {}", result.valid().len());
    Ok(())
}
