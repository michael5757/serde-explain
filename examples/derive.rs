//! Run with cargo run --example derive --features derive
use serde::Deserialize;
use serde_explain::{Explain, Schema};

#[derive(Deserialize, Explain)]
#[schemars(crate = "serde_explain::schemars")]
struct Account {
    #[serde(rename = "userName")]
    name: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let schema = Schema::of::<Account>()?;
    let report = schema.batch::<Account>(br#"[{"userName":"Ada"},{"userNmae":"Sam"}]"#)?;
    println!("Accepted {}", report.valid()[0].value.name);
    for e in report.rejected()[0].errors() {
        println!("{}", e.render(""));
    }
    Ok(())
}
