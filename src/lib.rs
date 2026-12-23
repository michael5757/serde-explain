#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![doc = include_str!("../README.md")]

mod conversion;
mod diagnostic;
#[cfg(any(feature = "csv", feature = "yaml", feature = "toml"))]
pub mod formats;
mod insights;
mod report;
mod retry;
mod schema;
mod statistics;
mod stream;
mod untagged;
mod validation;
#[cfg(any(feature = "axum", feature = "actix-web"))]
pub mod web;

pub use insights::ErrorCode;
pub use retry::RetryBatch;
pub use schema::{Change, Schema};
#[cfg(feature = "derive")]
pub use schemars::{self, JsonSchema as Explain};

use serde::Deserialize;
use serde_json::value::RawValue;

pub use conversion::{coerce, Coerced};
pub use diagnostic::{Diagnostic, Kind};
pub use report::{Accepted, Rejection, Report};
pub use statistics::Statistics;
pub use stream::Stream;
pub use untagged::{untagged, Attempts};
pub use validation::ValidationErrors;

/// Decodes the elements of a JSON array independently. Equivalent to [`from_slice`].
///
/// # Errors
/// Returns a document diagnostic if the input cannot be read as one JSON array.
/// Individual type errors appear in [`Report::rejected`].
pub fn from_str<'de, T: Deserialize<'de>>(input: &'de str) -> Result<Report<T>, Diagnostic> {
    from_slice(input.as_bytes())
}

/// Decodes a JSON array from bytes. The type parameter is **one element**.
///
/// Records can borrow from the input. Each rejection carries a zero-based
/// index and a JSON Pointer starting at the array root.
///
/// # Errors
/// Returns a document diagnostic for malformed input or a non-array root.
pub fn from_slice<'de, T: Deserialize<'de>>(input: &'de [u8]) -> Result<Report<T>, Diagnostic> {
    from_slice_with(input, parse_record)
}

/// Decodes a batch with an explicit record parser such as [`untagged`].
/// The parser receives one complete JSON value. Return record-relative
/// diagnostics and the batch adds the original array index.
///
/// # Errors
/// A malformed array fails before the parser is called.
pub fn from_slice_with<'de, T>(
    input: &'de [u8],
    mut parser: impl FnMut(&'de [u8]) -> Result<T, Diagnostic>,
) -> Result<Report<T>, Diagnostic> {
    // Frame the entire array before invoking any user deserializer. RawValue
    // preserves duplicate keys, number spelling and borrowed strings.
    let records: Vec<&RawValue> = serde_json::from_slice(input).map_err(Diagnostic::document)?;
    // Avoid repeated growth on ordinary imports without committing an
    // unbounded allocation for large target types or mostly invalid batches.
    let capacity = records
        .len()
        .min(2_097_152 / std::mem::size_of::<Accepted<T>>());
    let mut valid = Vec::with_capacity(capacity);
    let mut rejected = Vec::new();
    for (index, raw) in records.into_iter().enumerate() {
        match parser(raw.get().as_bytes()) {
            Ok(value) => valid.push(Accepted { index, value }),
            Err(error) => rejected.push(Rejection::at(index, error)),
        }
    }
    Ok(Report::new(valid, rejected))
}

/// Decodes exactly one JSON value of any shape, including an object or array.
///
/// # Errors
/// Returns the first deserialization error, or a diagnostic for trailing data.
pub fn parse_record<'de, T: Deserialize<'de>>(input: &'de [u8]) -> Result<T, Diagnostic> {
    let mut decoder = serde_json::Deserializer::from_slice(input);
    let value = serde_path_to_error::deserialize(&mut decoder).map_err(Diagnostic::tracked)?;
    decoder.end().map_err(Diagnostic::document)?;
    Ok(value)
}
