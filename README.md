# serde-explain

One bad price in a JSON array can make `serde_json::from_str::<Vec<Product>>`
fail the entire import. With `serde-explain`, you get the products that parsed
and a list of the ones that didn't. Both lists keep the original array indices.

For example, decoding `[12, "17", 300, 9]` as a batch of `u8` gives you
`12` and `9` at indices 0 and 3. The other records have different problems.
`/1` is a string, and `/2` is outside the range of a `u8`.

## Install

Add these dependencies to your application's `Cargo.toml` to use
[v0.4.0](https://github.com/michael5757/serde-explain/releases/tag/v0.4.0)
directly from GitHub. If you're upgrading from 0.3, change the tag and
keep your existing feature flags.

```toml
[dependencies]
serde-explain = { git = "https://github.com/michael5757/serde-explain.git", tag = "v0.4.0" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
```

The default build includes JSON, streaming, schema checks, diagnostics and
retries. Enable only the adapters you need in the dependency's `features` list.

| Feature | Use it for |
| --- | --- |
| `csv` | CSV records with a header row |
| `yaml` | A YAML sequence |
| `toml` | A named array of TOML tables |
| `derive` | A structural schema generated from a Rust type using Schemars |
| `axum` | Axum 0.8 handlers |
| `actix-web` | Actix Web 4 handlers |
| `garde` | Declarative validation with Garde 0.23 |

## Import a batch

Pass the type of **one record** to `from_str`. Use `from_slice` instead if
you already have a byte buffer.

```rust
use serde::Deserialize;
use serde_explain::{from_str, Diagnostic};

#[derive(Deserialize)]
struct Product {
    name: String,
    price_cents: u32,
}

fn main() -> Result<(), Diagnostic> {
    let input = r#"[
        {"name": "Pen", "price_cents": 150},
        {"name": "Ink", "price_cents": "500"},
        {"name": "Pad", "price_cents": 300}
    ]"#;

    let report = from_str::<Product>(input)?;
    for row in report.valid() {
        println!("#{}: {} ({} cents)", row.index, row.value.name, row.value.price_cents);
    }
    for row in report.rejected() {
        println!("Check {}", row.error.pointer);
    }
    Ok(())
}
```

```text
#0: Pen (150 cents)
#2: Pad (300 cents)
Check /1/price_cents
```

The price of the ink is a quoted string. Serde expects an unsigned integer.
If your application accepts both forms, opt in on the price field.

## Accept quoted numbers and booleans

Some suppliers quote prices but always send IDs as numbers. You can accept
both price formats while keeping the ID strict. Use `Coerced<T>` to track
which fields arrived as text, or use `deserialize_with` to keep a plain
Rust field when you don't need that information.

```rust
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
        {"id":1,"price_cents":"400","active":"true"},
        {"id":"2","price_cents":500,"active":false}
    ]"#;
    let report = from_str::<Product>(input)?;
    let product = &report.valid()[0].value;
    assert_eq!(product.id, 1);
    assert!(product.active);
    assert!(product.price_cents.was_converted());
    assert_eq!(product.price_cents.into_inner(), 400);
    assert_eq!(report.rejected()[0].error.pointer, "/1/id");
    Ok(())
}
```

| Target | Accepted examples | Rejected examples |
| --- | --- | --- |
| `u8` | `12`, `"12"`, `"255"` | `"256"`, `"-1"`, `"1.0"`, `"1e2"` |
| `i32` | `-5`, `"-5"` | `"+5"`, `"05"`, `" 5 "` |
| `f32`, `f64` | `"12.5"`, `"1e3"` | `"NaN"`, `"inf"`, `"12,5"` |
| `bool` | `true`, `"true"`, `"false"` | `1`, `"0"`, `"True"`, `"yes"` |

All primitive Rust integer widths are supported, including 128-bit integers.
Quoted text must contain a single JSON literal of the target type with no
surrounding whitespace. Integer conversion never goes through a float.
Floating-point results can round. Overflow to infinity and nonzero values
that round to zero are rejected. For money, prefer integer minor units.

- Use `Option<Coerced<u32>>` for nullable numbers or `Vec<Coerced<bool>>`
  for a list. The string `"null"` is never treated as a missing value.
- `Coerced::Native` and `Coerced::Converted` serialize as the underlying
  scalar. Record the origin before serialization if you need it later.
- Conversion runs during decoding. A failed conversion produces a data error
  and skips validation for that record. A converted zero can still fail a
  positive-price rule. Run `cargo run --example conversion` to see both cases.
- Each selected field buffers its raw JSON token and parses it separately.
  Use a direct JSON decoder. Serde may buffer fields internally for
  `flatten` or untagged enums, which can prevent access to the raw token.

## Check business rules

Serde can tell you whether a price fits in a `u32`. Only your application
knows whether zero is a valid price. Call `validate_with` on the report to
check every decoded record. No extra dependencies are required.

```rust
use serde::Deserialize;
use serde_explain::{from_str, Kind};

#[derive(Deserialize)]
struct Offer {
    price: u32,
    currency: String,
}

fn main() -> Result<(), serde_explain::Diagnostic> {
    let input = r#"[
        {"price": 0, "currency": ""},
        {"price": "20", "currency": "USD"},
        {"price": 20, "currency": "USD"}
    ]"#;
    let report = from_str::<Offer>(input)?.validate_with(|offer, errors| {
        if offer.price == 0 {
            errors.field("price", "price must be positive");
        }
        if offer.currency.is_empty() {
            errors.field("currency", "currency is required");
        }
    });

    assert_eq!(report.valid()[0].index, 2);
    assert_eq!(report.rejected().len(), 2);
    let first = &report.rejected()[0];
    assert_eq!(first.error.kind, Kind::Validation);
    assert_eq!(first.errors().count(), 2);
    assert_eq!(report.rejected()[1].error.kind, Kind::Data);
    Ok(())
}
```

Use `errors.reject(message)` for a rule that spans the whole record, or
`errors.at(["items", "0", "price"], message)` for a nested value. Pass
unescaped keys. The library adds the record index and escapes each token.

Every rejected record appears once. Its first error stays in `row.error`.
Use `row.errors()` to iterate over all failures. In JSON, additional failures
appear under `error.related` only when present. A second validation pass
sees only the records that passed the first. To collect several failures
on one record, run those checks together.

### Optional Garde integration

If your types already implement `garde::Validate`, enable the `garde`
feature and call `report.validate()`. Garde 0.23 requires Rust 1.87 or newer.

```toml
[dependencies]
serde-explain = { git = "https://github.com/michael5757/serde-explain.git", tag = "v0.4.0", features = ["garde"] }
serde = { version = "1", features = ["derive"] }
garde = { version = "0.23", features = ["derive"] }
```

Run `cargo run --features garde --example garde` for a complete example.
For rules that need application settings, pass a shared context to
`report.validate_with_context(&settings)`. Garde paths use the field names
reported by Garde. If Serde renames a field, use a custom check with the
wire key when you need an exact pointer into the input.

## Explain untagged enums

When Serde tells you that no variant matched, the individual errors are often
already gone. Give `untagged` the candidate constructors explicitly so it can
try each payload type against the original bytes. This works with existing
tuple variants and with closures that construct other enum shapes.

```rust
use serde_explain::{from_slice_with, untagged, Diagnostic};

enum Contact {
    Id(u64),
    Name(String),
}

fn contact(input: &[u8]) -> Result<Contact, Diagnostic> {
    untagged(input, "Id", Contact::Id)
        .or_variant("Name", Contact::Name)
        .finish()
}

fn main() -> Result<(), Diagnostic> {
    let report = from_slice_with(br#"[7, false, "Alice"]"#, contact)?;
    let row = &report.rejected()[0];
    assert_eq!(row.index, 1);
    let candidates: Vec<_> = row.errors().map(|d| d.variant).collect();
    assert_eq!(candidates, [Some("Id"), Some("Name")]);
    assert_eq!(row.error.pointer, "/1");
    Ok(())
}
```

The first match wins. Try specific shapes before permissive ones. On failure
you get the first error for each attempted variant, including its label, path
and position. For a single record, call `contact(bytes)` and inspect the first
diagnostic and its `related()` list. Invalid JSON produces a document error
without candidate labels. Ordinary derived enums keep their Serde behavior.
Trying several candidates can decode the same bytes several times.

## Stream a file

Use `Stream` when you can act on each record as it arrives. Wrap files in
`std::io::BufReader`. Use owned fields such as `String` because the decoder
reuses its input buffer. The callback receives each accepted value or
rejection, including the original zero-based index.

```rust
use serde_explain::Stream;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let input = b"10\ninvalid\n0\n30\n";
    let stats = Stream::<u32>::new()
        .validate_with(|n, errors| {
            if *n == 0 {
                errors.reject("must be positive");
            }
        })
        .json_lines(&input[..], |result| match result {
            Ok(row) => println!("Accepted {}", row.value),
            Err(row) => println!("Check line {}", row.index + 1),
        })?;
    assert_eq!(stats.syntax_errors, 1);
    assert_eq!(stats.validation_errors, 1);
    assert_eq!(stats.acceptance_rate(), Some(0.5));

    let array = Stream::<u32>::new().array(&b"[1, false, 2]"[..], |row| {
        if let Ok(row) = row {
            println!("{}", row.value);
        }
    })?;
    assert_eq!(array.accepted, 2);
    Ok(())
}
```

| Method | Boundary | What happens on malformed input |
| --- | --- | --- |
| `json_lines` | One JSON value per physical line | Reject that line and continue. Blank lines count. A final newline is optional. |
| `array` | One element of a top-level array | Stop on broken array syntax or trailing data. Type mismatches only reject the affected element. |

I/O failures stop either method. On a fatal error, callbacks already run
are **not rolled back** and the method returns an error instead of final
statistics. Use the in-memory batch API when you must check the complete
array before processing anything. Streaming memory depends on the largest
record or line plus anything kept by your callback. It has no built-in size
limit. Bound individual records when handling untrusted input.

For an explicit enum decoder, use `Stream::with_decoder(contact)` in place
of `Stream::<Contact>::new()`. Stream checks use a single `validate_with`
callback. A later call replaces that callback.

## Measure data quality

Call `report.statistics()` on a batch or use the statistics returned by a
completed stream. Both paths use the same counters.

- `accepted` includes values accepted after opted-in conversions.
- `data_errors`, `syntax_errors`, `validation_errors` and `io_errors` count
  rejected records by the first diagnostic. Incomplete lines count as syntax
  errors. Reader failures are fatal, separate from record-level I/O errors.
- `rejected()` counts each rejected record once. `diagnostics` counts every
  failed rule or enum candidate for rejected records.
- `total()` is the sum of accepted and rejected records. `acceptance_rate()`
  returns the accepted fraction from 0 to 1, or `None` for an empty input.

Serialize the counters with Serde. Derived totals and rates are methods.
Statistics retain no original values, paths or error messages. To count
specific converted fields, inspect `Coerced::was_converted()` on those fields.

## One record

Use `parse_record` for one complete JSON value, including a single array.

```rust
use serde_explain::parse_record;
use std::collections::BTreeMap;

let input = br#"{"counts":[3, true]}"#;
let error = parse_record::<BTreeMap<String, Vec<u32>>>(input).unwrap_err();
assert_eq!(error.pointer, "/counts/1");
assert!(error.detail().contains("expected u32"));
```

## When does a batch fail?

| Input | Result |
| --- | --- |
| `[1, "2", 3]` for `u32` | Accepted indices 0 and 2, rejected index 1 |
| `[false, null]` for `u32` | Successful report with two rejections |
| `[]` | Successful empty report |
| `[1, 2,` or `[1] [2]` | Document error, no report |
| `{"n":1}` | Non-array root, document error |

Check `report.rejected()` even when the batch call succeeds. Use
`report.into_parts()` to move both vectors out without cloning.

## Diagnostics

- `pointer` is a best-effort [JSON Pointer](https://www.rfc-editor.org/rfc/rfc6901).
  In a batch the first token is the index. The empty string means the root.
  A missing field usually points to the containing object. Flattened fields,
  untagged enums and custom deserializers can obscure the exact path.
- `kind` distinguishes decoder errors from `Kind::Validation` rule failures.
  The human-readable text in `detail()` can change across Serde versions.
- `line` and `column` locate the decoder's failure, sometimes at the end of a
  token. They are relative to the raw element for a batch rejection, or to
  the full input for a document error and for `parse_record`. The column
  counts bytes. Zero can indicate a missing position or a line boundary.
- Validation happens after decoding, so its line and column are both zero.
- Each diagnostic stores the original error text, which may contain input
  values. Formatting and serializing a diagnostic omit that text. Object
  keys still appear in paths. A full report also includes accepted data.
  Review these fields before logging or sharing.

To export only rejections, add `serde_json = "1"` to your dependencies.

```rust
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let report = serde_explain::from_slice::<u8>(br#"[12, "private"]"#)?;
    let json = serde_json::to_string(report.rejected())?;
    assert!(!json.contains("private"));
    assert!(json.contains("/1"));
    Ok(())
}
```

## Scope and cost

The batch decoder first reads the array as borrowed `serde_json::value::RawValue`
slices. It then decodes each element separately with `serde_path_to_error`.
This preserves duplicate keys for the target deserializer and allows borrowed
fields. It also scans elements twice and needs memory for the input, one slice
per record and both output partitions. Set input size limits in your application.

Standard decoding stops at the first error in each element. Validation can report
multiple failures on a decoded element. Neither step repairs broken JSON
or saves rejected payloads. Keep the input if you need to retry records.

## Find misspelled keys and compare schemas

Suppose an import starts sending `emial` where you expect `email`.
You can check the keys before decoding and offer a suggestion without
silently changing the customer's data.

```rust
use serde_explain::{Schema, ErrorCode};
use serde_json::{json, Value};

let schema = Schema::infer(&json!({"email": "", "orders": 0}));
let report = schema.batch::<Value>(br#"[{"emial":"a@example.org","orders":3}]"#).unwrap();
let typo = report.rejected()[0].errors()
    .find(|e| e.code() == ErrorCode::UnknownField).unwrap();
assert_eq!(typo.pointer, "/0/emial");
assert_eq!(typo.suggestion(), Some("email"));
assert_eq!(report.errors_by_field()["/email"], 1);

let next = Schema::infer(&json!({"email": "", "orders": "3"}));
assert_eq!(schema.diff(&next).len(), 1);
```

Build the schema from **one record**, then call `schema.observe(&sample)`
for more examples. Keys present in every observed object are required.
Arrays combine observations from all their elements. You can store a
snapshot with `serde_json::to_string(&schema)` and reload it with
`serde_json::from_str::<Schema>`. Snapshots keep names and types, so treat
dynamic keys as potentially sensitive.

`Schema::diff` reports added keys, removed keys, type changes and changes
in required status. Paths use JSON Pointer escaping and `/*` for array
elements. Two nonempty arrays are compared by element shape. Empty arrays
give no evidence about element types. A rename appears as a removal and
an addition. A sample describes what you've seen, not every possible input.

Use `Schema::check` for a JSON value, `Schema::decode` for one record, or
`Schema::batch` for an array. These checks are strict about unexpected keys
and run **before** field conversions. They inspect a `serde_json::Value`,
then pass the original bytes to the typed decoder only if the checks pass.
Avoid this extra step for imports that deliberately accept unknown keys
or multiple wire formats. For a Rust type, see `examples/derive.rs`.

## Read diagnostics

Call `error.code().as_str()` for the machine-readable code. Use
`error.render(record)` in a local debugging tool to see the source line
and a caret when Serde provides a location. This method explicitly shows
the source and error detail. Don't send that output to a public client.
Schema checks run on a parsed value, so they identify a path without a
line number. Suggestions require a unique nearby key and never rewrite input.

Use `report.errors_by_kind()`, `errors_by_code()`, `errors_by_field()` or
`most_common_errors(5)` to group diagnostics. Grouping strips the outer
record index and keeps nested indices. A single rejected row can contribute
several diagnostics. See the [API guide](docs/api.md) for the code table
and compatibility notes, and the [benchmark notes](docs/performance.md)
for measurements and reproducible workloads.

## Retry rejected rows

```rust
use serde_explain::{Coerced, RetryBatch};

let batch = RetryBatch::<u16>::from_slice(br#"[1,"2","0","bad"]"#).unwrap();
let report = batch.retry_checked(
    |_, bytes| Coerced::<u16>::parse(bytes).map(Coerced::into_inner),
    |qty, errors| {
        if *qty == 0 {
            errors.reject("expected a positive quantity");
        }
    },
).into_report();
assert_eq!(report.valid()[1].index, 1);
assert_eq!(report.rejected()[0].index, 2);
assert_eq!(report.total(), 4);
```

`RetryBatch` borrows the input JSON array and keeps a slice per record.
Each pass replaces the current failures with the new outcomes, preserving
the original indices. `retry_with` only runs the supplied decoder.
`retry_checked` also runs your new rules on successfully retried values.
Neither rechecks previously accepted rows. Use `validate_with` to recheck
all accepted rows. Keep a copy of earlier diagnostics if you need a history.

## Read other formats

With `features = ["csv", "yaml", "toml"]`, all three calls below return
the same kind of batch report. Each adapter also works independently.

```rust
#[cfg(all(feature = "csv", feature = "yaml", feature = "toml"))]
fn main() -> Result<(), serde_explain::Diagnostic> {
    use serde_explain::formats;
    #[derive(serde::Deserialize)]
    struct Row { qty: u32 }
    let csv = formats::csv::<Row>(&b"qty\n2\nbad\n"[..])?;
    let yaml = formats::yaml::<Row>("- qty: 2\n- qty: bad")?;
    let toml = formats::toml::<Row>("[[rows]]\nqty=2\n[[rows]]\nqty='bad'", "rows")?;
    for report in [csv, yaml, toml] {
        assert_eq!(report.valid()[0].value.qty, 2);
        assert_eq!(report.rejected()[0].error.pointer, "/1/qty");
    }
    Ok(())
}
# #[cfg(not(all(feature = "csv", feature = "yaml", feature = "toml")))]
# fn main() {}
```

CSV reads from a reader, skips the header when numbering records, and
handles multiline quoted cells. Missing or duplicate headers fail the
document. YAML and TOML load the document in memory and decode each element
to an owned Rust value. TOML pointers start at the selected array. The
JSON-specific raw scalar adapters, streaming and retries remain JSON-only.

## Return HTTP errors

Enable `axum` or `actix-web` and add the corresponding framework to your
application. Call `serde_explain::web::batch::<Order>(&body)?` from a handler
that takes the framework's byte extractor and returns
`Result<_, serde_explain::web::BatchError>`. A malformed array returns 400.
Any rejected record returns 422 with a count, first failed index and code.
To include business rules, call `from_slice`, then `validate_with`, then
`require_all()`. See `examples/web.rs` for both routes. Set your own body
size and content-type policy in the application.

## Local checks and examples

```sh
git clone --branch v0.4.0 https://github.com/michael5757/serde-explain.git
cd serde-explain
cargo test --locked
cargo test --locked --all-features
cargo run --example quality
cargo run --example retry
cargo run --example formats --features csv,yaml,toml
cargo run --example derive --features derive
cargo run --example web --features axum,actix-web
cargo bench --bench import
cargo run --example conversion
cargo run --example untagged
cargo run --example stream
cargo run --example validation
cargo run --features garde --example garde
cargo run --example batch
cargo run --example single
cargo run --example rejections
cargo fmt --all -- --check
cargo clippy --all-targets --all-features --locked -- -D warnings
cargo doc --no-deps --all-features --open
```

The examples in this checkout cover conversions, untagged enums, streaming,
validation, nested errors and exporting rejections.
See the [contributing guide](https://github.com/michael5757/serde-explain/blob/main/CONTRIBUTING.md)
for local checks and the [changelog](https://github.com/michael5757/serde-explain/blob/main/CHANGELOG.md)
for version history. Please report security concerns
[privately](https://github.com/michael5757/serde-explain/security/advisories/new).

## License

Choose either the [MIT License](https://github.com/michael5757/serde-explain/blob/main/LICENSE-MIT)
or the [Apache License 2.0](https://github.com/michael5757/serde-explain/blob/main/LICENSE-APACHE).
