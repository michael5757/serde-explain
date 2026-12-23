use crate::{
    diagnostic::escape_token, from_slice_with, parse_record, Diagnostic, ErrorCode, Kind, Report,
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Structural snapshot. Contains field names and types, never sample values.
/// Observed object keys are required if present in every object at that level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schema {
    types: BTreeSet<String>,
    fields: BTreeMap<String, Schema>,
    required: BTreeSet<String>,
    items: Option<Box<Schema>>,
}

/// A difference from a previous schema. The path uses JSON Pointer escaping
/// and an extra /* segment for array items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "change", rename_all = "snake_case")]
#[non_exhaustive]
pub enum Change {
    /// A new key appeared.
    Added {
        /// New path.
        path: String,
    },
    /// A key disappeared.
    Removed {
        /// Old path.
        path: String,
    },
    /// An existing key changed its required status.
    Required {
        /// Field path.
        path: String,
        /// Whether the field is now required.
        required: bool,
    },
    /// Observed types changed.
    Types {
        /// Field path.
        path: String,
        /// Original types.
        before: Vec<String>,
        /// Current types.
        after: Vec<String>,
    },
}

fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::String(_) => "string",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

impl Schema {
    /// Infers the shape of one JSON value. Array elements share one merged shape.
    pub fn infer(sample: &Value) -> Self {
        let mut schema = Self::default();
        schema.observe(sample);
        schema
    }

    /// Extends this snapshot with another example of the same record type.
    pub fn observe(&mut self, sample: &Value) {
        let first = self.types.insert(kind(sample).into());
        match sample {
            Value::Object(map) => {
                if first {
                    self.required.extend(map.keys().cloned());
                } else {
                    self.required.retain(|k| map.contains_key(k));
                }
                for (k, v) in map {
                    self.fields.entry(k.clone()).or_default().observe(v);
                }
            }
            Value::Array(values) => {
                for value in values {
                    self.items
                        .get_or_insert_with(Default::default)
                        .observe(value);
                }
            }
            _ => {}
        }
    }

    /// Returns deterministic, nested changes from this snapshot to the next.
    pub fn diff(&self, next: &Self) -> Vec<Change> {
        let mut out = Vec::new();
        self.compare(next, "", &mut out);
        out
    }

    fn compare(&self, next: &Self, path: &str, out: &mut Vec<Change>) {
        if self.types != next.types {
            out.push(Change::Types {
                path: path.into(),
                before: self.types.iter().cloned().collect(),
                after: next.types.iter().cloned().collect(),
            });
        }
        for (key, old) in &self.fields {
            let path = format!("{path}/{}", escape_token(key));
            if let Some(new) = next.fields.get(key) {
                let required = next.required.contains(key);
                if self.required.contains(key) != required {
                    out.push(Change::Required {
                        path: path.clone(),
                        required,
                    });
                }
                old.compare(new, &path, out);
            } else {
                out.push(Change::Removed { path });
            }
        }
        for key in next.fields.keys().filter(|k| !self.fields.contains_key(*k)) {
            out.push(Change::Added {
                path: format!("{path}/{}", escape_token(key)),
            });
        }
        if let (Some(a), Some(b)) = (&self.items, &next.items) {
            a.compare(b, &format!("{path}/*"), out);
        }
    }

    /// Checks required keys, unknown keys and types. Suggestions never mutate input.
    pub fn check(&self, record: &Value) -> Vec<Diagnostic> {
        let mut out = Vec::new();
        self.inspect(record, "", &mut out);
        out
    }

    fn inspect(&self, value: &Value, path: &str, out: &mut Vec<Diagnostic>) {
        let actual = kind(value);
        if !self.types.is_empty()
            && !self.types.contains(actual)
            && !(actual == "integer" && self.types.contains("number"))
        {
            out.push(Diagnostic::issue(
                Kind::Data,
                path.into(),
                format!("expected {:?}, found {actual}", self.types),
            ));
            return;
        }
        if let Value::Object(map) = value {
            for (key, v) in map {
                let child = format!("{path}/{}", escape_token(key));
                if let Some(expected) = self.fields.get(key) {
                    expected.inspect(v, &child, out);
                } else {
                    let hint = if self.fields.len() <= 128 {
                        closest(key, self.fields.keys().filter(|s| !map.contains_key(*s)))
                    } else {
                        None
                    };
                    out.push(
                        Diagnostic::issue(Kind::Data, child, "unknown field".into())
                            .tagged(ErrorCode::UnknownField, hint),
                    );
                }
            }
            for key in &self.required {
                if !map.contains_key(key) {
                    out.push(
                        Diagnostic::issue(
                            Kind::Data,
                            format!("{path}/{}", escape_token(key)),
                            "missing required field".into(),
                        )
                        .tagged(ErrorCode::MissingField, None),
                    );
                }
            }
        }
        if let (Value::Array(array), Some(items)) = (value, &self.items) {
            for (i, v) in array.iter().enumerate() {
                items.inspect(v, &format!("{path}/{i}"), out);
            }
        }
    }

    /// Checks one record, then decodes from the original bytes with Serde.
    /// # Errors
    /// Returns all schema failures together or the first decoder failure.
    pub fn decode<'a, T: Deserialize<'a>>(&self, bytes: &'a [u8]) -> Result<T, Diagnostic> {
        let value = parse_record::<Value>(bytes)?;
        let mut issues = self.check(&value).into_iter();
        if let Some(mut first) = issues.next() {
            first.related.extend(issues);
            return Err(first);
        }
        parse_record(bytes)
    }

    /// Checks each element against the schema before typed decoding.
    /// # Errors
    /// Only invalid array framing fails the entire import.
    pub fn batch<'a, T: Deserialize<'a>>(&self, input: &'a [u8]) -> Result<Report<T>, Diagnostic> {
        from_slice_with(input, |bytes| self.decode(bytes))
    }

    /// Builds a structural schema for a type deriving Schemars' JsonSchema.
    /// # Errors
    /// Fails on unsupported unions, maps, recursive models or missing types.
    #[cfg(feature = "derive")]
    pub fn of<T: schemars::JsonSchema>() -> Result<Self, String> {
        let root = serde_json::to_value(schemars::schema_for!(T)).map_err(|e| e.to_string())?;
        Self::from_definition(&root, &root, 0)
    }

    #[cfg(feature = "derive")]
    fn from_definition(root: &Value, node: &Value, depth: u8) -> Result<Self, String> {
        if depth > 48 {
            return Err("recursive schema or excessive depth".into());
        }
        if let Some(reference) = node["$ref"].as_str() {
            let def = reference
                .strip_prefix('#')
                .and_then(|p| root.pointer(p))
                .ok_or("unresolved reference")?;
            return Self::from_definition(root, def, depth + 1);
        }
        if ["oneOf", "anyOf", "allOf", "prefixItems"]
            .iter()
            .any(|k| node.get(k).is_some())
        {
            return Err("unions and tuples require an explicit sample".into());
        }
        let mut result = Self::default();
        match &node["type"] {
            Value::String(s) => {
                result.types.insert(s.clone());
            }
            Value::Array(types) => {
                for t in types {
                    result
                        .types
                        .insert(t.as_str().ok_or("invalid type")?.to_owned());
                }
            }
            _ => return Err("expected a concrete structural type".into()),
        }
        if let Some(keys) = node["required"].as_array() {
            for k in keys {
                result
                    .required
                    .insert(k.as_str().ok_or("invalid key")?.to_owned());
            }
        }
        if node["additionalProperties"].is_object() || node["additionalProperties"] == true {
            return Err("open maps require an explicit sample".into());
        }
        if let Some(fields) = node["properties"].as_object() {
            for (k, v) in fields {
                result
                    .fields
                    .insert(k.clone(), Self::from_definition(root, v, depth + 1)?);
            }
        }
        if let Some(items) = node.get("items") {
            result.items = Some(Box::new(Self::from_definition(root, items, depth + 1)?));
        }
        Ok(result)
    }
}

// Bound the work for unknown keys. Avoid suggesting a key on ties.
fn closest<'a>(name: &str, keys: impl Iterator<Item = &'a String>) -> Option<String> {
    if name.len() > 64 || name.len() < 3 {
        return None;
    }
    let mut best = if name.chars().count() >= 6 { 3 } else { 2 };
    let mut selected = None;
    for key in keys {
        if key.len() > 64 {
            continue;
        }
        let distance = strsim::osa_distance(name, key);
        if distance < best {
            best = distance;
            selected = Some(key);
        } else if distance == best {
            selected = None;
        }
    }
    selected.cloned()
}
