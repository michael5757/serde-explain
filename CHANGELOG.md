# Changelog

## 0.1.0

- Decode JSON arrays into accepted and rejected records with original indices.
- Decode individual JSON values with path tracking and a trailing-input check.
- Expose the first error for each rejected record as a serializable diagnostic
  with a JSON Pointer, error category, line and byte column.
- Support values that borrow from the input and opt-in decoder messages.
