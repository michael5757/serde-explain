# Changelog

## 0.3.0 (unreleased)

- Accept quoted integers, floats and booleans on selected fields with
  `#[serde(deserialize_with = "serde_explain::coerce")]`.
- Use `Coerced<T>` to distinguish native values from converted ones.
  Serialization writes the typed value without its origin.
- Keep conversion failures separate from subsequent business rule failures.
  Existing types keep their decoding behavior until they opt in.

No new dependencies or Cargo features are required. Run
`cargo run --example conversion` for a mixed batch.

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
