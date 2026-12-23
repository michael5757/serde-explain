//! Run with cargo run --example rejections
use serde_explain::from_slice;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = br#"[42, "17", 1000, 0]"#;
    let report = from_slice::<u8>(input)?;
    // Export only diagnostics. Neither accepted values nor raw error messages
    // are included in this projection.
    println!("{}", serde_json::to_string_pretty(report.rejected())?);
    let (valid, rejected) = report.into_parts();
    assert_eq!(valid.len(), 2);
    assert_eq!(rejected.len(), 2);
    Ok(())
}
