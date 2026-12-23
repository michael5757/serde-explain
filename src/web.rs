//! HTTP adapters for endpoints that require every JSON record to pass.
//! Use framework byte extractors to apply your application's request limits.

use crate::{Diagnostic, Report};
use serde::{de::DeserializeOwned, Serialize};

/// Response body for failed imports. No raw values, keys, or decoder messages.
#[derive(Debug, Serialize)]
pub struct BatchError {
    /// HTTP status code. Document errors use 400, record failures use 422.
    pub status: u16,
    /// Number of failed records. Zero for a document error.
    pub rejected: usize,
    /// First failed record, if any.
    pub index: Option<usize>,
    /// Stable code for the first issue.
    pub code: crate::ErrorCode,
}

impl From<Diagnostic> for BatchError {
    fn from(error: Diagnostic) -> Self {
        Self {
            status: 400,
            rejected: 0,
            index: None,
            code: error.code(),
        }
    }
}

impl<T> Report<T> {
    /// Returns all decoded values in input order, or a redacted HTTP error.
    /// # Errors
    /// Any rejected record fails the whole request.
    pub fn require_all(self) -> Result<Vec<T>, BatchError> {
        if let Some(first) = self.rejected().first() {
            return Err(BatchError {
                status: 422,
                rejected: self.rejected().len(),
                index: Some(first.index),
                code: first.error.code(),
            });
        }
        Ok(self
            .into_parts()
            .0
            .into_iter()
            .map(|row| row.value)
            .collect())
    }
}

/// Decodes a JSON array in an Axum or Actix Web handler.
/// # Errors
/// Returns a redacted 400 or 422 response on failure.
pub fn batch<T: DeserializeOwned>(body: &[u8]) -> Result<Vec<T>, BatchError> {
    crate::from_slice(body)?.require_all()
}

#[cfg(feature = "axum")]
impl axum::response::IntoResponse for BatchError {
    fn into_response(self) -> axum::response::Response {
        let status = axum::http::StatusCode::from_u16(self.status)
            .unwrap_or(axum::http::StatusCode::BAD_REQUEST);
        (status, axum::Json(self)).into_response()
    }
}

#[cfg(feature = "actix-web")]
impl std::fmt::Display for BatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Import failed ({})", self.code.as_str())
    }
}

#[cfg(feature = "actix-web")]
impl actix_web::ResponseError for BatchError {
    fn status_code(&self) -> actix_web::http::StatusCode {
        actix_web::http::StatusCode::from_u16(self.status)
            .unwrap_or(actix_web::http::StatusCode::BAD_REQUEST)
    }
    fn error_response(&self) -> actix_web::HttpResponse {
        actix_web::HttpResponse::build(self.status_code()).json(self)
    }
}
