use crate::{diagnostic::escape_token, Diagnostic};

/// Collects rule failures for one element in [`crate::Report::validate_with`].
///
/// Messages are available via [`Diagnostic::detail`]. Paths appear in serialized
/// reports, so avoid putting private values in path tokens.
pub struct ValidationErrors {
    index: usize,
    first: Option<Diagnostic>,
}

impl ValidationErrors {
    pub(crate) fn new(index: usize) -> Self {
        Self { index, first: None }
    }

    /// The original zero-based position of the element being checked.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Rejects the entire element, for example when two fields conflict.
    pub fn reject(&mut self, message: impl Into<String>) {
        self.at(std::iter::empty::<&str>(), message);
    }

    /// Reports a failure at a single JSON key. Slashes and tildes are escaped.
    pub fn field(&mut self, key: &str, message: impl Into<String>) {
        self.at([key], message);
    }

    /// Records a range violation on a single field (SE004).
    pub fn out_of_range(&mut self, key: &str, message: impl Into<String>) {
        self.coded(key, message.into(), crate::ErrorCode::OutOfRange);
    }

    /// Records a format violation on a single field (SE005).
    pub fn invalid_format(&mut self, key: &str, message: impl Into<String>) {
        self.coded(key, message.into(), crate::ErrorCode::InvalidFormat);
    }

    fn coded(&mut self, key: &str, message: String, code: crate::ErrorCode) {
        let path = format!("/{}/{}", self.index, escape_token(key));
        self.push(Diagnostic::validation(path, message).tagged(code, None));
    }

    /// Reports a nested failure. Supply raw tokens such as `["items", "0", "sku"]`.
    /// The record index is added automatically. Use the original JSON key names.
    pub fn at<I, S>(&mut self, tokens: I, message: impl Into<String>)
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        let mut pointer = format!("/{}", self.index);
        for token in tokens {
            pointer.push('/');
            pointer.push_str(&escape_token(token.as_ref()));
        }
        self.push(Diagnostic::validation(pointer, message.into()));
    }

    fn push(&mut self, issue: Diagnostic) {
        if let Some(first) = &mut self.first {
            first.related.push(issue);
        } else {
            self.first = Some(issue);
        }
    }

    pub(crate) fn finish(self) -> Option<Diagnostic> {
        self.first
    }
}

#[cfg(feature = "garde")]
mod adapter {
    use crate::Report;

    impl<T: garde::Validate> Report<T> {
        /// Runs all Garde rules with a default context.
        ///
        /// The optional `garde` feature enables this method. Validation paths use
        /// Garde's field names, which can differ from keys renamed by Serde.
        pub fn validate(self) -> Self
        where
            T::Context: Default,
        {
            self.validate_with_context(&T::Context::default())
        }

        /// Runs Garde rules with the same application context for every record.
        pub fn validate_with_context(self, context: &T::Context) -> Self {
            self.validate_with(|value, errors| {
                if let Err(report) = value.validate_with(context) {
                    if report.is_empty() {
                        errors.reject("validation failed without a reported rule");
                    }
                    for (path, error) in report.into_inner() {
                        // Garde's Display form cannot distinguish dotted keys from
                        // nested fields. Its Serde representation preserves boundaries.
                        match tokens(&path) {
                            Some(path) => errors.at(path, error.message()),
                            None => errors.reject(error.message()),
                        }
                    }
                }
            })
        }
    }

    // Garde 0.23 serializes a path as ordered [kind, component] pairs.
    // Fall back to the record itself if a component cannot be interpreted.
    fn tokens(path: &garde::Path) -> Option<Vec<String>> {
        let encoded = serde_json::to_value(path).ok()?;
        let mut result = Vec::new();
        for part in encoded.as_array()? {
            match part.get(0)?.as_str()? {
                "key" | "index" => result.push(part.get(1)?.as_str()?.to_owned()),
                "none" => {}
                _ => return None,
            }
        }
        Some(result)
    }
}
