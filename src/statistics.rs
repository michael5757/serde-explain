use crate::{Kind, Rejection, Report};
use serde::Serialize;

/// Constant-size counts. Each rejected record belongs to one category.
/// Multiple failed rules or enum candidates increase only the diagnostic count.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Statistics {
    /// Records that passed decoding and any requested validation.
    pub accepted: usize,
    /// Type mismatches, including unsuccessful scalar conversions.
    pub data_errors: usize,
    /// Decoded records rejected by business rules.
    pub validation_errors: usize,
    /// Invalid or incomplete JSON records.
    pub syntax_errors: usize,
    /// Record-level I/O errors returned by custom parsers.
    pub io_errors: usize,
    /// Individual failures across all rejected records.
    pub diagnostics: usize,
}

impl Statistics {
    /// Total rejected records, regardless of how many issues each has.
    pub fn rejected(&self) -> usize {
        self.data_errors + self.validation_errors + self.syntax_errors + self.io_errors
    }

    /// Number of records processed.
    pub fn total(&self) -> usize {
        self.accepted + self.rejected()
    }

    /// Fraction accepted, from zero to one. Empty inputs have no rate.
    pub fn acceptance_rate(&self) -> Option<f64> {
        let total = self.total();
        (total != 0).then(|| self.accepted as f64 / total as f64)
    }

    pub(crate) fn reject(&mut self, row: &Rejection) {
        self.diagnostics += row.errors().count();
        match row.error.kind {
            Kind::Data => self.data_errors += 1,
            Kind::Validation => self.validation_errors += 1,
            Kind::Syntax | Kind::Eof => self.syntax_errors += 1,
            Kind::Io => self.io_errors += 1,
        }
    }
}

impl<T> Report<T> {
    /// Summarizes the current partitions without copying values or messages.
    pub fn statistics(&self) -> Statistics {
        let mut stats = Statistics {
            accepted: self.valid().len(),
            ..Statistics::default()
        };
        for row in self.rejected() {
            stats.reject(row);
        }
        stats
    }
}
