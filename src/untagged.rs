use crate::{parse_record, Diagnostic};
use serde::Deserialize;
use serde_json::value::RawValue;

/// An ordered set of attempts created by [`untagged`].
#[must_use = "call finish() to read the result"]
pub struct Attempts<'de, T> {
    input: &'de [u8],
    result: Result<T, Diagnostic>,
}

/// Tries a payload type inferred from the supplied enum constructor.
/// Call `.or_variant(name, constructor)` for each additional candidate, then
/// `.finish()`. The first match wins, just like an untagged Serde enum.
/// Only explicitly supplied variants are tried.
pub fn untagged<'de, T, V: Deserialize<'de>>(
    input: &'de [u8],
    name: &'static str,
    constructor: impl FnOnce(V) -> T,
) -> Attempts<'de, T> {
    let result = parse_record(input).map(constructor).map_err(|mut error| {
        // Keep malformed JSON separate from a valid document with no matching shape.
        match serde_json::from_slice::<&RawValue>(input) {
            Err(syntax) => Diagnostic::document(syntax),
            Ok(_) => {
                error.variant = Some(name);
                error
            }
        }
    });
    Attempts { input, result }
}

impl<'de, T> Attempts<'de, T> {
    /// Tries another shape only when all earlier candidates failed.
    pub fn or_variant<V: Deserialize<'de>>(
        mut self,
        name: &'static str,
        constructor: impl FnOnce(V) -> T,
    ) -> Self {
        if let Err(first) = &mut self.result {
            if first.variant.is_some() {
                match parse_record(self.input) {
                    Ok(value) => self.result = Ok(constructor(value)),
                    Err(mut error) => {
                        error.variant = Some(name);
                        first.related.push(error);
                    }
                }
            }
        }
        self
    }

    /// Returns the first successful match.
    ///
    /// # Errors
    /// Returns a document error or the first candidate failure, with the rest
    /// available through [`Diagnostic::related`].
    pub fn finish(self) -> Result<T, Diagnostic> {
        self.result
    }
}
