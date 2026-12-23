//! Run with cargo run --example validation
use serde::Deserialize;
use serde_explain::{from_str, Diagnostic};

#[derive(Deserialize)]
struct Interval {
    start: u32,
    end: u32,
}

fn main() -> Result<(), Diagnostic> {
    let input = r#"[{"start":2,"end":1},{"start":8,"end":10},{"start":9,"end":30}]"#;
    let report = from_str::<Interval>(input)?.validate_with(|interval, errors| {
        if interval.start >= interval.end {
            errors.reject("start must be earlier than end");
        }
        if interval.end > 24 {
            errors.field("end", "end must be at most 24");
        }
    });

    for row in report.rejected() {
        println!("{}: {}", row.error.pointer, row.error.detail());
    }
    assert_eq!(report.valid()[0].index, 1);
    Ok(())
}
