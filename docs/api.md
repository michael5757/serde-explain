# API compatibility and diagnostics

## Moving from 0.3 to 0.4

Existing JSON entry points, the Garde feature, callback signatures and the
serialized shape of ordinary diagnostics stay the same. Schema checking
and retry require explicit calls. The default build adds `strsim` for
transposition-aware spelling suggestions. The web, format and schema derive
dependencies are optional.

Choose the smallest API that fits the import.

| Input or goal | Entry point | What stays in memory |
| --- | --- | --- |
| One JSON value | `parse_record` | The supplied bytes and decoded value |
| Array, with borrowed output | `from_slice` | Source, temporary element slices and report |
| Retry failed JSON records | `RetryBatch::from_slice` | Source, slice index and current report |
| File larger than available memory | `Stream::array` or `Stream::json_lines` | Largest element or line, reader buffers and data kept by the callback |
| Schema preflight | `Schema::check` or `Schema::batch` | Schema and parsed values during the check |
| CSV | `formats::csv` | Reader buffers, headers and report |
| YAML or TOML | `formats::yaml` or `formats::toml` | The parsed document and output |
| Reject partial HTTP submissions | `web::batch` or `Report::require_all` | Request bytes and decoded records |

## Machine-readable errors

Use `Diagnostic::code()` or `ErrorCode::as_str()`. Message wording and
line positions depend on the underlying decoder. The code is deliberately
separate from the default diagnostic JSON so existing consumers can keep
their current schema. The HTTP adapter includes it.

| Code | Meaning | Where it comes from |
| --- | --- | --- |
| SE001 | Missing field | Schema checks, missing TOML array or CSV header |
| SE002 | Invalid type or other data error | Typed deserialization or a schema type mismatch |
| SE003 | Unknown field | Schema checks |
| SE004 | Outside a range | Explicit `errors.out_of_range` |
| SE005 | Invalid format | Explicit `errors.invalid_format` |
| SE006 | Enum mismatch | Explicit untagged attempts |
| SE007 | Validation | General rules and Garde |
| SE008 | Conversion | Explicit `Coerced::<T>::parse` |
| SE009 | Duplicate field | Duplicate CSV headers |
| SE010 | Syntax or incomplete input | Invalid documents and invalid line framing |
| SE011 | I/O | Decoder or reader errors exposed as diagnostics |

Typed Serde errors often expose only a category and a sentence. For example,
a missing Rust field can yield SE002 with plain decoding. Use a structural
schema to get SE001. The library does not parse the English sentence to
guess a code. Similarly, a conversion inside a derived struct can surface
as SE002. The explicit scalar API can identify the operation and return SE008.

## Schema boundaries

`Schema::infer` takes a trusted example. Call `observe` on additional
examples to merge types and mark keys optional. Profiles contain keys,
including user-supplied map keys. Keep them private when appropriate.

The `derive` feature exports Schemars' `JsonSchema` derive as `Explain`
and re-exports Schemars so consumers can use the macro without a separate
direct dependency. See [the example](../examples/derive.rs). Use the
`schemars(crate = "serde_explain::schemars")` attribute when using the
re-export. `Schema::of` checks structural types, required fields, arrays
and object properties. It treats unexpected keys as errors, even if Serde
would ignore them. It does not enforce numeric bounds, formats or every JSON
Schema keyword. Use typed decoding and business rules for those constraints.
Complex unions, open maps and recursive models can require sample inference.
Derived schema traversal has a depth limit of 48.

Suggestions compare a misspelling with absent expected keys using optimal
string alignment distance. A single edit is allowed for short names and
two for names of six characters or more. Ties, names shorter than three
bytes, names over 64 bytes and objects with more than 128 expected keys
do not get suggestions. Suggestions never rename keys.

Schema snapshots are serializable. If you persist them across application
versions, save your own version identifier beside each snapshot and keep
a fixture for migration tests. Schema comparison reports evidence of
change. It cannot prove whether all downstream consumers are compatible.

## What stays stable

The public contract covers zero-based indices, preserved input order,
one rejection per record, JSON Pointer escaping, the distinction between
document errors and rejected records, and the SE codes above. Applications
should allow new non-exhaustive enum variants. Output from `Debug`,
`Display` and `render` is intended for readers. Snapshot internals and
the exact suggestion ranking may evolve.

Version 0.4 remains in the 0.x series. Pin or test upgrades across minor
versions. Before a 1.0 release, check downstream applications, review
dependency and compiler support, and run compatibility tests on each
supported platform. The local Windows test run alone cannot establish that
support.
