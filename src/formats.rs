//! Optional adapters for delimited text, YAML sequences and TOML tables.
//! Each adapter returns a regular [`Report`]. Row indices start at zero.

use crate::{Accepted, Diagnostic, Kind, Rejection, Report};
use serde::de::DeserializeOwned;

#[cfg(any(feature = "toml", feature = "yaml"))]
fn rows<T: DeserializeOwned, D: serde::Deserializer<'static>>(
    input: impl IntoIterator<Item = D>,
) -> Report<T> {
    let mut valid = Vec::new();
    let mut rejected = Vec::new();
    for (index, value) in input.into_iter().enumerate() {
        match serde_path_to_error::deserialize(value) {
            Ok(value) => valid.push(Accepted { index, value }),
            Err(e) => rejected.push(Rejection::at(
                index,
                Diagnostic::issue(
                    Kind::Data,
                    crate::diagnostic::path_pointer(Some(e.path())),
                    e.inner().to_string(),
                ),
            )),
        }
    }
    Report::new(valid, rejected)
}

/// Reads a YAML document containing a sequence of records.
/// # Errors
/// Invalid YAML and non-sequence roots fail the whole document.
#[cfg(feature = "yaml")]
pub fn yaml<T: DeserializeOwned>(input: &str) -> Result<Report<T>, Diagnostic> {
    let value: yaml_serde::Value = yaml_serde::from_str(input).map_err(|e| {
        let mut d = Diagnostic::issue(Kind::Syntax, String::new(), e.to_string());
        if let Some(location) = e.location() {
            d.line = location.line();
            d.column = location.column();
        }
        d
    })?;
    match value {
        yaml_serde::Value::Sequence(values) => Ok(rows(values)),
        _ => Err(Diagnostic::issue(
            Kind::Data,
            String::new(),
            "expected a YAML sequence".into(),
        )),
    }
}

/// Reads a named array in a TOML document, for example `[[orders]]`.
/// Paths are relative to that array.
/// # Errors
/// Invalid TOML, missing keys and non-array values are document errors.
#[cfg(feature = "toml")]
pub fn toml<T: DeserializeOwned>(input: &str, key: &str) -> Result<Report<T>, Diagnostic> {
    let mut table = toml::from_str::<toml::Table>(input)
        .map_err(|e| Diagnostic::issue(Kind::Syntax, String::new(), e.to_string()))?;
    let path = format!("/{}", crate::diagnostic::escape_token(key));
    match table.remove(key) {
        Some(toml::Value::Array(values)) => Ok(rows(values)),
        Some(_) => Err(Diagnostic::issue(
            Kind::Data,
            path,
            "expected a TOML array".into(),
        )),
        None => Err(
            Diagnostic::issue(Kind::Data, path, "missing TOML array".into())
                .tagged(crate::ErrorCode::MissingField, None),
        ),
    }
}

/// Reads CSV with a header row, retaining invalid records as diagnostics.
/// The CSV parser handles quoted fields, including embedded newlines.
/// # Errors
/// Missing, empty or duplicate headers and reader failures are fatal.
#[cfg(feature = "csv")]
pub fn csv<T: DeserializeOwned>(input: impl std::io::Read) -> Result<Report<T>, Diagnostic> {
    use crate::diagnostic::escape_token;
    let failure = |e: csv::Error| {
        Diagnostic::issue(
            if e.is_io_error() {
                Kind::Io
            } else {
                Kind::Syntax
            },
            String::new(),
            e.to_string(),
        )
    };
    let mut reader = csv::Reader::from_reader(input);
    let headers = reader.headers().map_err(failure)?.clone();
    if headers.is_empty() || headers.iter().any(|s| s.trim().is_empty()) {
        return Err(Diagnostic::issue(
            Kind::Data,
            String::new(),
            "expected nonempty CSV headers".into(),
        )
        .tagged(crate::ErrorCode::MissingField, None));
    }
    let mut seen = std::collections::HashSet::new();
    for key in &headers {
        if !seen.insert(key) {
            return Err(Diagnostic::issue(
                Kind::Data,
                format!("/{}", escape_token(key)),
                "duplicate CSV header".into(),
            )
            .tagged(crate::ErrorCode::DuplicateField, None));
        }
    }
    let mut valid = Vec::new();
    let mut rejected = Vec::new();
    for (index, record) in reader.deserialize::<T>().enumerate() {
        match record {
            Ok(value) => valid.push(Accepted { index, value }),
            Err(e) if e.is_io_error() => return Err(failure(e)),
            Err(e) => {
                let mut d = match e.kind() {
                    csv::ErrorKind::Deserialize { err, .. } => {
                        let key = err
                            .field()
                            .and_then(|n| headers.get(n as usize))
                            .map(|k| format!("/{}", escape_token(k)))
                            .unwrap_or_default();
                        Diagnostic::issue(Kind::Data, key, e.to_string())
                    }
                    _ => Diagnostic::issue(Kind::Syntax, String::new(), e.to_string()),
                };
                d.line = e.position().map_or(0, |p| p.line() as usize);
                rejected.push(Rejection::at(index, d));
            }
        }
    }
    Ok(Report::new(valid, rejected))
}
