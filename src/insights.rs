use crate::{Diagnostic, Kind, Report};
use serde::Serialize;
use std::collections::BTreeMap;

/// Stable codes for applications. Use `as_str` for wire protocols.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Ord, PartialOrd, Serialize)]
#[non_exhaustive]
pub enum ErrorCode {
    /// A required property is absent.
    #[serde(rename = "SE001")]
    MissingField,
    /// A value failed to decode or has the wrong shape.
    #[serde(rename = "SE002")]
    InvalidType,
    /// A property is outside the expected schema.
    #[serde(rename = "SE003")]
    UnknownField,
    /// An explicit range check failed.
    #[serde(rename = "SE004")]
    OutOfRange,
    /// An explicit format check failed.
    #[serde(rename = "SE005")]
    InvalidFormat,
    /// A supplied enum candidate did not match.
    #[serde(rename = "SE006")]
    EnumMismatch,
    /// An application rule failed.
    #[serde(rename = "SE007")]
    Validation,
    /// An explicit scalar conversion failed.
    #[serde(rename = "SE008")]
    Conversion,
    /// Duplicate input field, such as a repeated CSV header.
    #[serde(rename = "SE009")]
    DuplicateField,
    /// Malformed or incomplete document.
    #[serde(rename = "SE010")]
    Syntax,
    /// Input could not be read.
    #[serde(rename = "SE011")]
    Io,
}
impl ErrorCode {
    /// Machine-readable form, independent of message wording.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::MissingField => "SE001",
            Self::InvalidType => "SE002",
            Self::UnknownField => "SE003",
            Self::OutOfRange => "SE004",
            Self::InvalidFormat => "SE005",
            Self::EnumMismatch => "SE006",
            Self::Validation => "SE007",
            Self::Conversion => "SE008",
            Self::DuplicateField => "SE009",
            Self::Syntax => "SE010",
            Self::Io => "SE011",
        }
    }
}

impl Diagnostic {
    pub(crate) fn issue(kind: Kind, pointer: String, message: String) -> Self {
        let mut d = Self::validation(pointer, message);
        d.kind = kind;
        d
    }

    pub(crate) fn tagged(mut self, code: ErrorCode, suggestion: Option<String>) -> Self {
        self.hint = Some(Box::new((code, suggestion)));
        self
    }

    /// A stable category. Standard Serde data failures use SE002 because
    /// Serde does not preserve their specific cause as structured data.
    pub fn code(&self) -> ErrorCode {
        if let Some(h) = &self.hint {
            return h.0;
        }
        if self.variant.is_some() {
            return ErrorCode::EnumMismatch;
        }
        match self.kind {
            Kind::Data => ErrorCode::InvalidType,
            Kind::Validation => ErrorCode::Validation,
            Kind::Syntax | Kind::Eof => ErrorCode::Syntax,
            Kind::Io => ErrorCode::Io,
        }
    }

    /// A possible replacement for an unknown key. No input is changed.
    pub fn suggestion(&self) -> Option<&str> {
        self.hint.as_ref()?.1.as_deref()
    }

    /// Renders a diagnostic with an optional caret. Pass only the relevant
    /// record for batch errors. This explicitly reveals source data and details.
    pub fn render(&self, source: &str) -> String {
        let mut output = format!(
            "[{}] {}\n{}",
            self.code().as_str(),
            self,
            self.detail().escape_debug()
        );
        if let Some(key) = self.suggestion() {
            output.push_str(&format!("\nDid you mean {key:?}?"));
        }
        if self.line > 0 && self.column > 0 {
            if let Some(line) = source.lines().nth(self.line - 1) {
                let safe = |s: &str| s.chars().flat_map(char::escape_default).collect::<String>();
                let mut col = (self.column - 1).min(line.len());
                while !line.is_char_boundary(col) {
                    col -= 1;
                }
                output.push_str(&format!(
                    "\n{} | {}\n{} | {}^",
                    self.line,
                    safe(line),
                    " ".repeat(self.line.to_string().len()),
                    " ".repeat(safe(&line[..col]).len())
                ));
            }
        }
        output
    }
}

impl<T> Report<T> {
    /// Returns the most frequent record-relative paths, breaking ties by path.
    pub fn most_common_errors(&self, limit: usize) -> Vec<(&str, usize)> {
        let mut fields: Vec<_> = self.errors_by_field().into_iter().collect();
        fields.sort_unstable_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(b.0)));
        fields.truncate(limit);
        fields
    }

    /// Counts individual failures by coarse category.
    pub fn errors_by_kind(&self) -> BTreeMap<Kind, usize> {
        let mut counts = BTreeMap::new();
        for error in self.rejected().iter().flat_map(|row| row.errors()) {
            *counts.entry(error.kind).or_default() += 1;
        }
        counts
    }

    /// Counts individual issues per record-relative pointer. Root errors use "".
    pub fn errors_by_field(&self) -> BTreeMap<&str, usize> {
        let mut counts = BTreeMap::new();
        for error in self.rejected().iter().flat_map(|r| r.errors()) {
            let path = error
                .pointer
                .strip_prefix('/')
                .and_then(|p| p.find('/').map(|i| &p[i..]))
                .unwrap_or("");
            *counts.entry(path).or_default() += 1;
        }
        counts
    }

    /// Counts all diagnostics, including related errors, by stable code.
    pub fn errors_by_code(&self) -> BTreeMap<ErrorCode, usize> {
        let mut counts = BTreeMap::new();
        for error in self.rejected().iter().flat_map(|r| r.errors()) {
            *counts.entry(error.code()).or_default() += 1;
        }
        counts
    }
}
