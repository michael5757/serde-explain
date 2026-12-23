use serde::{de::Error, Deserialize, Deserializer, Serialize};
use serde_json::value::RawValue;

/// A JSON scalar with its origin. Use this instead of [`coerce`] if you need
/// to know which values arrived as strings. Serialization emits the typed
/// scalar alone, so origin information is local to this decoding pass.
///
/// Supports Rust integer types, `bool`, `f32` and `f64`. Use
/// `Option<Coerced<T>>` for nullable fields or `Vec<Coerced<T>>` for lists.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum Coerced<T> {
    /// The input already had the requested JSON type.
    Native(T),
    /// A JSON string was parsed as the requested type.
    Converted(T),
}

impl<T> Coerced<T> {
    /// Converts a complete JSON scalar, retaining its origin on success.
    ///
    /// # Errors
    /// Returns SE008 on conversion failure, preserving syntax errors separately.
    pub fn parse<'de>(bytes: &'de [u8]) -> Result<Self, crate::Diagnostic>
    where
        Self: Deserialize<'de>,
    {
        crate::parse_record(bytes).map_err(|e| {
            if e.kind == crate::Kind::Data {
                e.tagged(crate::ErrorCode::Conversion, None)
            } else {
                e
            }
        })
    }
    /// Whether the original JSON token was a string.
    pub fn was_converted(&self) -> bool {
        matches!(self, Self::Converted(_))
    }

    /// Returns the typed scalar and discards its origin.
    pub fn into_inner(self) -> T {
        match self {
            Self::Native(value) | Self::Converted(value) => value,
        }
    }
}

impl<T> AsRef<T> for Coerced<T> {
    fn as_ref(&self) -> &T {
        match self {
            Self::Native(value) | Self::Converted(value) => value,
        }
    }
}

/// Opts a field into strict conversion from a JSON string.
///
/// Use `#[serde(deserialize_with = "serde_explain::coerce")]` on a supported
/// scalar. Unannotated fields keep their normal Serde behavior.
///
/// # Errors
/// Rejects whitespace, non-JSON spellings, mismatched types, out-of-range
/// integers and non-finite floats. Float conversion can round.
/// Requires a JSON deserializer that supports raw values.
pub fn coerce<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    Coerced<T>: Deserialize<'de>,
{
    Coerced::<T>::deserialize(deserializer).map(Coerced::into_inner)
}

// Reuse the target type's JSON parser instead of going through f64 or
// serde_json::Value. Both can lose precision for large integer literals.
fn decode<'de, D, T>(
    deserializer: D,
    valid: impl FnOnce(&T, &str) -> bool,
) -> Result<Coerced<T>, D::Error>
where
    D: Deserializer<'de>,
    T: serde::de::DeserializeOwned,
{
    let raw = Box::<RawValue>::deserialize(deserializer)?;
    let converted = raw.get().starts_with('"');
    let decoded;
    let token = if converted {
        decoded = serde_json::from_str::<String>(raw.get()).map_err(D::Error::custom)?;
        decoded.as_str()
    } else {
        raw.get()
    };
    let invalid = || {
        D::Error::custom(format!(
            "expected {} or a string containing a valid {} literal",
            std::any::type_name::<T>(),
            std::any::type_name::<T>()
        ))
    };
    if token.trim() != token {
        return Err(invalid());
    }
    let value = serde_json::from_str::<T>(token).map_err(|_| invalid())?;
    if !valid(&value, token) {
        return Err(invalid());
    }
    Ok(if converted {
        Coerced::Converted(value)
    } else {
        Coerced::Native(value)
    })
}

macro_rules! impl_scalar {
    ($check:expr; $($ty:ty),+ $(,)?) => {$(
        impl<'de> Deserialize<'de> for Coerced<$ty> {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                decode::<D, $ty>(deserializer, $check)
            }
        }
    )+};
}

impl_scalar!(|_, _| true; bool, u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);

// Reject values that overflow to infinity or silently underflow to zero.
impl_scalar!(|value, token| {
    value.is_finite() && (*value != 0.0 || !token
        .split(['e', 'E']).next().unwrap_or_default()
        .bytes().any(|b| matches!(b, b'1'..=b'9')))
}; f32, f64);
