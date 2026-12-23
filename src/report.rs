use crate::Diagnostic;
use serde::Serialize;

/// A decoded record and its position in the input array.
#[derive(Debug, Serialize)]
pub struct Accepted<T> {
    /// Zero-based input index, including earlier rejected elements.
    pub index: usize,
    /// The deserialized value.
    pub value: T,
}

/// The first failure for a rejected element. The original record is not copied.
#[derive(Debug, Serialize)]
pub struct Rejection {
    /// Zero-based input index.
    pub index: usize,
    /// Diagnostic with a pointer relative to the array root.
    pub error: Diagnostic,
}

/// The two partitions of an input array. Each preserves input order.
///
/// A successful parse can have zero valid records. Check [`Report::rejected`]
/// before treating a batch as fully successful.
#[derive(Debug, Serialize)]
#[must_use = "check the report for rejected records"]
pub struct Report<T> {
    valid: Vec<Accepted<T>>,
    rejected: Vec<Rejection>,
}

impl<T> Report<T> {
    pub(crate) fn new(valid: Vec<Accepted<T>>, rejected: Vec<Rejection>) -> Self {
        Self { valid, rejected }
    }

    /// Successfully decoded elements in input order.
    pub fn valid(&self) -> &[Accepted<T>] {
        &self.valid
    }

    /// Failed elements in input order.
    pub fn rejected(&self) -> &[Rejection] {
        &self.rejected
    }

    /// Total number of array elements, including rejections.
    pub fn total(&self) -> usize {
        self.valid.len() + self.rejected.len()
    }

    /// Takes ownership of both partitions without cloning their contents.
    pub fn into_parts(self) -> (Vec<Accepted<T>>, Vec<Rejection>) {
        (self.valid, self.rejected)
    }
}
