# Changelog

## 0.2.0 (unreleased)

- Check decoded records with `Report::validate_with` and keep the original
  indices when validation and decoding failures occur in the same batch.
- Report multiple rule failures per record with `Rejection::errors()`.
  Serialized diagnostics include `related` only for additional failures.
- Distinguish business rules from decoding failures with `Kind::Validation`.
- Enable the optional `garde` feature for derived checks and shared context.
  Existing callers keep the same decoding behavior without enabling a feature.

## 0.1.0

- Decode JSON arrays into accepted and rejected records with original indices.
- Decode individual JSON values with path tracking and a trailing-input check.
- Expose the first error for each rejected record as a serializable diagnostic
  with a JSON Pointer, error category, line and byte column.
- Support values that borrow from the input and opt-in decoder messages.
