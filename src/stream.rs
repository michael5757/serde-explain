use crate::{parse_record, Accepted, Diagnostic, Rejection, Statistics, ValidationErrors};
use serde::de::{DeserializeOwned, Deserializer, SeqAccess, Visitor};
use serde_json::value::RawValue;
use std::{
    fmt,
    io::{self, BufRead, Read},
};

type Parser<'a, T> = dyn FnMut(&[u8]) -> Result<T, Diagnostic> + 'a;
type Check<'a, T> = dyn FnMut(&T, &mut ValidationErrors) + 'a;

/// Incremental import of JSON arrays or JSON Lines. The callback receives
/// each result before the next record is decoded. Values must own their data.
/// Memory use depends on the largest record, plus anything the callback retains.
pub struct Stream<'a, T> {
    custom: bool,
    parse: Box<Parser<'a, T>>,
    check: Option<Box<Check<'a, T>>>,
}

impl<'a, T: DeserializeOwned + 'a> Default for Stream<'a, T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<'a, T: DeserializeOwned + 'a> Stream<'a, T> {
    /// Uses the standard JSON decoder.
    pub fn new() -> Self {
        Self {
            custom: false,
            parse: Box::new(|bytes| parse_record(bytes)),
            check: None,
        }
    }
}

impl<'a, T> Stream<'a, T> {
    /// Sets a custom record decoder, for example a function using [`crate::untagged`].
    pub fn with_decoder(parse: impl FnMut(&[u8]) -> Result<T, Diagnostic> + 'a) -> Self {
        Self {
            parse: Box::new(parse),
            custom: true,
            check: None,
        }
    }

    /// Sets the rule callback, replacing any previous callback. It runs only on
    /// decoded records. Report multiple violations in one call if needed.
    #[must_use]
    pub fn validate_with(mut self, check: impl FnMut(&T, &mut ValidationErrors) + 'a) -> Self {
        self.check = Some(Box::new(check));
        self
    }

    fn process(
        &mut self,
        bytes: &[u8],
        line: bool,
        stats: &mut Statistics,
    ) -> Result<Accepted<T>, Rejection> {
        let index = stats.total();
        // A typed decoder can fail on a wrong opening token before it
        // encounters broken syntax. Recheck only failed default decodes.
        // Custom parsers must always receive a complete JSON frame.
        let decoded = if !line {
            (self.parse)(bytes)
        } else if self.custom {
            serde_json::from_slice::<&RawValue>(bytes)
                .map_err(Diagnostic::document)
                .and_then(|_| (self.parse)(bytes))
        } else {
            (self.parse)(bytes).map_err(|err| {
                if err.kind == crate::Kind::Data {
                    if let Err(syntax) = serde_json::from_slice::<&RawValue>(bytes) {
                        return Diagnostic::document(syntax);
                    }
                }
                err
            })
        };
        let row = decoded
            .map_err(|error| Rejection::at(index, error))
            .and_then(|value| {
                if let Some(check) = &mut self.check {
                    let mut errors = ValidationErrors::new(index);
                    check(&value, &mut errors);
                    if let Some(error) = errors.finish() {
                        return Err(Rejection { index, error });
                    }
                }
                Ok(Accepted { index, value })
            });
        match &row {
            Ok(_) => stats.accepted += 1,
            Err(row) => stats.reject(row),
        }
        row
    }

    /// Reads one JSON value per physical line. Blank lines count as rejections.
    /// Line numbers in pointers are zero-based. A malformed line does not stop
    /// subsequent lines from being processed.
    ///
    /// # Errors
    /// Reader failures stop the import. Earlier callbacks have already run.
    pub fn json_lines(
        mut self,
        mut reader: impl BufRead,
        mut emit: impl FnMut(Result<Accepted<T>, Rejection>),
    ) -> io::Result<Statistics> {
        let mut stats = Statistics::default();
        let mut line = Vec::new();
        loop {
            line.clear();
            if reader.read_until(b'\n', &mut line)? == 0 {
                break;
            }
            if line.last() == Some(&b'\n') {
                line.pop();
            }
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            emit(self.process(&line, true, &mut stats));
        }
        Ok(stats)
    }

    /// Processes one top-level JSON array. Wrap files in [`io::BufReader`].
    ///
    /// # Errors
    /// Invalid array syntax, trailing data and I/O failures stop the import.
    /// Earlier callbacks have already run. Use [`crate::from_slice`] if you
    /// need to check the whole array before processing its first element.
    pub fn array(
        mut self,
        reader: impl Read,
        mut emit: impl FnMut(Result<Accepted<T>, Rejection>),
    ) -> Result<Statistics, Diagnostic> {
        let mut decoder = serde_json::Deserializer::from_reader(reader);
        let mut stats = Statistics::default();
        decoder
            .deserialize_seq(ArrayVisitor(|raw: &RawValue| {
                emit(self.process(raw.get().as_bytes(), false, &mut stats));
            }))
            .map_err(Diagnostic::document)?;
        decoder.end().map_err(Diagnostic::document)?;
        Ok(stats)
    }
}

struct ArrayVisitor<F>(F);

impl<'de, F: FnMut(&RawValue)> Visitor<'de> for ArrayVisitor<F> {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a JSON array")
    }
    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
        while let Some(raw) = seq.next_element::<Box<RawValue>>()? {
            (self.0)(&raw);
        }
        Ok(())
    }
}
