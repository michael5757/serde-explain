//! Run with cargo run --example quality
use serde_explain::{Diagnostic, Schema};
use serde_json::{json, Value};

fn main() -> Result<(), Diagnostic> {
    let schema = Schema::infer(&json!({"email":"","orders":0}));
    let data = br#"[{"emial":"a@example.org","orders":5},{"email":"b@example.org","orders":4}]"#;
    let report = schema.batch::<Value>(data)?;
    for rejection in report.rejected() {
        for issue in rejection.errors() {
            println!("{}", issue.render(""));
        }
    }
    println!("Most frequent paths: {:?}", report.most_common_errors(5));
    let current = Schema::infer(&json!({"email":"","orders":"4","active":true}));
    for change in schema.diff(&current) {
        println!("{change:?}");
    }
    Ok(())
}
