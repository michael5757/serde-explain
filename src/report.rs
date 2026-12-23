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

/// One rejected element. The original record is not copied.
#[derive(Debug, Serialize)]
pub struct Rejection {
    /// Zero-based input index.
    pub index: usize,
    /// First diagnostic. Use [`Self::errors`] to include all failed rules.
    pub error: Diagnostic,
}

impl Rejection {
    pub(crate) fn at(index: usize, mut error: Diagnostic) -> Self {
        let prefix = format!("/{index}");
        for issue in &mut error.related {
            issue.pointer.insert_str(0, &prefix);
        }
        if error.pointer.is_empty() {
            error.pointer = prefix;
        } else {
            error.pointer.insert_str(0, &prefix);
        }
        Self { index, error }
    }

    /// The first diagnostic followed by any additional failures for this record.
    pub fn errors(&self) -> impl Iterator<Item = &Diagnostic> {
        std::iter::once(&self.error).chain(self.error.related())
    }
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

    /// Successfully decoded elements that passed any requested checks, in input order.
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

    /// Checks each accepted record once and moves failures into the rejected
    /// partition. A second call only sees the remaining accepted records.
    ///
    /// The callback receives a shared reference to the value and a fresh
    /// [`crate::ValidationErrors`] collector for that record. Input indices stay
    /// unchanged. Validation runs after decoding, so line and column are zero.
    ///
    /// ```
    /// let report = serde_explain::from_str::<i32>("[2,-1,0]").unwrap()
    ///     .validate_with(|n, errors| {
    ///         if *n < 0 {
    ///             errors.reject("expected a non-negative number");
    ///         }
    ///     });
    /// assert_eq!(report.rejected()[0].error.pointer, "/1");
    /// assert_eq!(report.valid()[1].index, 2);
    /// ```
    pub fn validate_with(
        mut self,
        mut check: impl FnMut(&T, &mut crate::ValidationErrors),
    ) -> Self {
        let previous = self.rejected.len();
        self.valid.retain(|row| {
            let mut errors = crate::ValidationErrors::new(row.index);
            check(&row.value, &mut errors);
            if let Some(error) = errors.finish() {
                self.rejected.push(Rejection {
                    index: row.index,
                    error,
                });
                false
            } else {
                true
            }
        });
        // Both groups are already ordered, and each index appears at most once.
        if previous > 0 && self.rejected.len() != previous {
            self.rejected.sort_unstable_by_key(|row| row.index);
        }
        self
    }

    /// Takes ownership of both partitions without cloning their contents.
    pub fn into_parts(self) -> (Vec<Accepted<T>>, Vec<Rejection>) {
        (self.valid, self.rejected)
    }
}
