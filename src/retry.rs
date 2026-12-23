use crate::{parse_record, Accepted, Diagnostic, Rejection, Report, ValidationErrors};
use serde::Deserialize;
use serde_json::value::RawValue;

/// A JSON array import that borrows its source for explicit retries.
/// The original bytes are never part of a serialized report.
pub struct RetryBatch<'a, T> {
    records: Vec<&'a RawValue>,
    report: Report<T>,
}

impl<'a, T: Deserialize<'a>> RetryBatch<'a, T> {
    /// Decodes the input and preserves its record boundaries.
    /// # Errors
    /// Returns a document diagnostic for malformed arrays.
    pub fn from_slice(input: &'a [u8]) -> Result<Self, Diagnostic> {
        Self::decode_with(input, parse_record)
    }
}
impl<'a, T> RetryBatch<'a, T> {
    /// Starts a retryable import with a custom record decoder.
    /// # Errors
    /// Returns a document diagnostic for malformed arrays.
    pub fn decode_with(
        input: &'a [u8],
        mut decoder: impl FnMut(&'a [u8]) -> Result<T, Diagnostic>,
    ) -> Result<Self, Diagnostic> {
        let records: Vec<&RawValue> =
            serde_json::from_slice(input).map_err(Diagnostic::document)?;
        let mut valid = Vec::new();
        let mut failed = Vec::new();
        for (index, raw) in records.iter().enumerate() {
            match decoder(raw.get().as_bytes()) {
                Ok(value) => valid.push(Accepted { index, value }),
                Err(error) => failed.push(Rejection::at(index, error)),
            }
        }
        Ok(Self {
            records,
            report: Report::new(valid, failed),
        })
    }

    /// Current partitions and diagnostics.
    pub fn report(&self) -> &Report<T> {
        &self.report
    }

    /// Validates all currently accepted rows, keeping their original input for retry.
    pub fn validate_with(mut self, check: impl FnMut(&T, &mut ValidationErrors)) -> Self {
        self.report = self.report.validate_with(check);
        self
    }

    /// Runs the new policy only on rejected rows. Successful rows keep their
    /// original indices. Return record-relative errors. Reapply business rules
    /// explicitly if a retry must satisfy them.
    pub fn retry_with(self, retry: impl FnMut(usize, &'a [u8]) -> Result<T, Diagnostic>) -> Self {
        self.retry_checked(retry, |_, _| {})
    }

    /// Decodes only the rejected rows and validates the retry candidates.
    /// Accepted rows from earlier passes are never rechecked or replaced.
    pub fn retry_checked(
        mut self,
        mut retry: impl FnMut(usize, &'a [u8]) -> Result<T, Diagnostic>,
        mut check: impl FnMut(&T, &mut ValidationErrors),
    ) -> Self {
        let (mut valid, old) = self.report.into_parts();
        let mut rejected = Vec::new();
        let before = valid.len();
        for row in old {
            let index = row.index;
            match retry(index, self.records[index].get().as_bytes()) {
                Ok(value) => {
                    let mut issues = ValidationErrors::new(index);
                    check(&value, &mut issues);
                    if let Some(error) = issues.finish() {
                        rejected.push(Rejection { index, error });
                    } else {
                        valid.push(Accepted { index, value });
                    }
                }
                Err(error) => rejected.push(Rejection::at(index, error)),
            }
        }
        if valid.len() != before && before != 0 {
            valid.sort_unstable_by_key(|r| r.index);
        }
        self.report = Report::new(valid, rejected);
        self
    }

    /// Drops the retry index and returns the current report.
    pub fn into_report(self) -> Report<T> {
        self.report
    }
}
