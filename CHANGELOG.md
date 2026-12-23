# Changelog

## [0.4.0](https://github.com/michael5757/serde-explain/releases/tag/v0.4.0) - 2026-12-23

### Import and inspect

- Check incoming keys and types against an observed schema. Compare snapshots
  for changes to nested fields, required keys and types. The optional
  `derive` feature builds structural profiles from Schemars types.
- Read diagnostic codes, get suggestions for misspelled keys and render
  a source excerpt when a position is available. Reports can group issues
  by field, kind or code.
- Retry only the rejected rows of a JSON array. Keep their original indices
  and optionally check business rules again on the recovered values.
- Read CSV, YAML sequences and TOML arrays using independent feature flags.
- Return redacted HTTP 400 and 422 responses from Axum or Actix Web handlers.

### Performance and compatibility

The default JSON Lines path avoids parsing every successful line twice.
Batch allocation now accounts for the input length and element size. See
[the benchmark notes](docs/performance.md) for methodology and limitations.

The 0.3 decoding and validation APIs remain available. Existing calls do
not enable strict schema checks or retries. The spelling suggestions use
one new default dependency, `strsim`. See [the API guide](docs/api.md)
before persisting snapshots or exposing diagnostics.

## [0.3.0](https://github.com/michael5757/serde-explain/releases/tag/v0.3.0) - 2026-12-23

- Diagnose untagged enums with explicit candidate constructors. On failure,
  each candidate keeps its own name, JSON Pointer and error detail.
- Process JSON arrays and JSON Lines one record at a time with `Stream`.
  Malformed lines are isolated. A broken array stops processing after any
  callbacks already delivered.
- Compare batch and stream quality with `Statistics`. Rejected records and
  individual diagnostics are counted separately.
- Accept quoted integers, floats and booleans on selected fields with
  `#[serde(deserialize_with = "serde_explain::coerce")]`.
- Use `Coerced<T>` to distinguish native values from converted ones.
  Serialization writes the typed value without its origin.
- Keep conversion failures separate from subsequent business rule failures.
  Existing types keep their decoding behavior until they opt in.

### Upgrading from 0.2.0

Update the Git dependency tag to `v0.3.0`. Existing fields still use
Serde's normal decoding rules. For explicit enum attempts, serialized
diagnostics now include the candidate name in `variant`. Other diagnostics
omit that key.

No new dependencies or Cargo features are required. Try the `conversion`,
`untagged` and `stream` examples with `cargo run --example <name>`.

## [0.2.0](https://github.com/michael5757/serde-explain/releases/tag/v0.2.0) - 2026-12-23

### Validation

- Check decoded records with `Report::validate_with` and keep the original
  indices when validation and decoding failures occur in the same batch.
- Report multiple rule failures per record with `Rejection::errors()`.
  Serialized diagnostics include `related` only for additional failures.
- Distinguish business rules from decoding failures with `Kind::Validation`.
- Enable the optional `garde` feature for derived checks and shared context.
  Existing callers keep the same decoding behavior without enabling a feature.

### Upgrading from 0.1.0

Change the Git dependency tag to `v0.2.0`. There is no need to change
existing calls to `from_str`, `from_slice` or `parse_record`. Validation is
opt-in and works on batch reports. Only decoded records reach your rules.
Validation diagnostics use zero for line and column because the checks
run on Rust values after parsing.

## 0.1.0

- Decode JSON arrays into accepted and rejected records with original indices.
- Decode individual JSON values with path tracking and a trailing-input check.
- Expose the first error for each rejected record as a serializable diagnostic
  with a JSON Pointer, error category, line and byte column.
- Support values that borrow from the input and opt-in decoder messages.
