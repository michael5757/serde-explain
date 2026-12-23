use serde::Serialize;
use serde_json::error::Category;
use serde_path_to_error::{Path, Segment};
use std::fmt;

/// Classification of a decoding or validation failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
#[non_exhaustive]
pub enum Kind {
    /// The value does not match the requested Rust type.
    Data,
    /// A decoded value failed an application rule.
    Validation,
    /// Invalid JSON syntax.
    Syntax,
    /// The input ended before the JSON value was complete.
    Eof,
    /// An input/output failure.
    Io,
}

/// A failure with its best known JSON location.
///
/// Ordinary formatting and serialization omit the decoder message. Pointers
/// still contain object keys. Inspect [`Diagnostic::detail`] only when appropriate.
#[derive(Serialize)]
pub struct Diagnostic {
    /// Error category.
    pub kind: Kind,
    /// Candidate name for an explicitly diagnosed untagged enum.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub variant: Option<&'static str>,
    /// RFC 6901 pointer. An empty string means the document root.
    /// Missing fields can only be located at their containing object.
    pub pointer: String,
    /// Decoder line, relative to the individual record for batch rejections.
    /// Starts at one, or zero when unavailable.
    pub line: usize,
    /// Decoder byte column, usually one-based. May be zero at a line boundary
    /// or when the decoder provides no position.
    pub column: usize,
    #[serde(skip)]
    detail: Box<str>,
    #[serde(skip)]
    pub(crate) hint: Option<Box<(crate::ErrorCode, Option<String>)>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) related: Vec<Diagnostic>,
}

impl Diagnostic {
    /// Full decoder or validation message. May contain private input values.
    pub fn detail(&self) -> &str {
        &self.detail
    }

    /// Other failed rules or enum candidates on this record, in attempt order.
    pub fn related(&self) -> &[Diagnostic] {
        &self.related
    }

    pub(crate) fn validation(pointer: String, detail: String) -> Self {
        Self {
            kind: Kind::Validation,
            variant: None,
            pointer,
            line: 0,
            column: 0,
            detail: detail.into_boxed_str(),
            hint: None,
            related: Vec::new(),
        }
    }

    pub(crate) fn document(error: serde_json::Error) -> Self {
        Self::new(None, &error)
    }

    pub(crate) fn tracked(error: serde_path_to_error::Error<serde_json::Error>) -> Self {
        Self::new(Some(error.path()), error.inner())
    }

    fn new(path: Option<&Path>, error: &serde_json::Error) -> Self {
        let kind = match error.classify() {
            Category::Data => Kind::Data,
            Category::Syntax => Kind::Syntax,
            Category::Eof => Kind::Eof,
            Category::Io => Kind::Io,
        };
        Self {
            kind,
            variant: None,
            pointer: path_pointer(path),
            line: error.line(),
            column: error.column(),
            detail: error.to_string().into_boxed_str(),
            hint: None,
            related: Vec::new(),
        }
    }
}

pub(crate) fn path_pointer(path: Option<&Path>) -> String {
    let mut pointer = String::new();
    if let Some(path) = path {
        for segment in path {
            let token = match segment {
                Segment::Seq { index } => index.to_string(),
                Segment::Map { key } | Segment::Enum { variant: key } => escape_token(key),
                // Stop at the last known ancestor instead of guessing a key.
                Segment::Unknown => break,
            };
            pointer.push('/');
            pointer.push_str(&token);
        }
    }
    pointer
}

impl fmt::Debug for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Diagnostic")
            .field("kind", &self.kind)
            .field("variant", &self.variant)
            .field("pointer", &self.pointer)
            .field("line", &self.line)
            .field("column", &self.column)
            .field("related", &self.related)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(name) = self.variant {
            write!(f, "{name}: ")?;
        }
        write!(f, "{:?} error at ", self.kind)?;
        if self.pointer.is_empty() {
            f.write_str("root")?;
        } else {
            write!(f, "{:?}", self.pointer)?;
        }
        if self.line != 0 {
            write!(f, " (line {}, column {})", self.line, self.column)?;
        }
        Ok(())
    }
}

impl std::error::Error for Diagnostic {}

pub(crate) fn escape_token(token: &str) -> String {
    if token.contains(['~', '/']) {
        token.replace('~', "~0").replace('/', "~1")
    } else {
        token.to_owned()
    }
}
