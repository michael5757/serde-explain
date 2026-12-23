use serde_explain::{from_slice, Coerced, Kind, Statistics, Stream, ValidationErrors};
use std::io::{self, BufReader, Read};

fn check(n: &Coerced<u8>, errors: &mut ValidationErrors) {
    if *n.as_ref() == 0 {
        errors.reject("zero");
        errors.field("rule", "second failure");
    }
}

#[test]
fn arrays_and_batches_agree_even_with_one_byte_buffers() {
    let data = br#"[0,1,"2","bad",null,4]"#;
    let batch = from_slice::<Coerced<u8>>(data)
        .unwrap()
        .validate_with(check);
    let mut seen = vec![];
    let stats = Stream::<Coerced<u8>>::new()
        .validate_with(check)
        .array(BufReader::with_capacity(1, &data[..]), |result| {
            seen.push(match result {
                Ok(row) => row.index,
                Err(row) => {
                    assert_eq!(row.error.pointer, format!("/{}", row.index));
                    row.index
                }
            });
        })
        .unwrap();
    assert_eq!(seen, [0, 1, 2, 3, 4, 5]);
    assert_eq!(stats, batch.statistics());
    assert_eq!((stats.total(), stats.accepted, stats.rejected()), (6, 3, 3));
    assert_eq!(
        (
            stats.validation_errors,
            stats.data_errors,
            stats.diagnostics
        ),
        (1, 2, 4)
    );
    assert_eq!(stats.acceptance_rate(), Some(0.5));
}

#[test]
fn lines_preserve_physical_positions_and_resume_after_corruption() {
    let data = b"1\r\n\n{bad\n\"x\"\n2";
    let mut bad = vec![];
    let stats = Stream::<u8>::new()
        .json_lines(&data[..], |result| {
            if let Err(row) = result {
                bad.push((row.index, row.error.pointer));
            }
        })
        .unwrap();
    assert_eq!(bad, [(1, "/1".into()), (2, "/2".into()), (3, "/3".into())]);
    assert_eq!(
        (stats.accepted, stats.syntax_errors, stats.data_errors),
        (2, 2, 1)
    );
}

#[test]
fn streaming_array_has_observable_progress_before_a_late_error() {
    for data in ["[1,2,", "[1,2] null"] {
        let mut accepted = vec![];
        let e = Stream::<u32>::new()
            .array(data.as_bytes(), |r| accepted.push(r.unwrap().value))
            .unwrap_err();
        assert_eq!(accepted, [1, 2]);
        assert!(matches!(e.kind, Kind::Syntax | Kind::Eof));
    }
    assert!(Stream::<u32>::new()
        .array(&b"{}"[..], |_| panic!())
        .is_err());
}

#[test]
fn empty_inputs_have_no_rate_and_no_phantom_record() {
    let empty = Statistics::default();
    assert_eq!(empty.acceptance_rate(), None);
    assert_eq!(
        Stream::<bool>::new()
            .array(&b"[]"[..], |_| panic!())
            .unwrap(),
        empty
    );
    assert_eq!(
        Stream::<bool>::new()
            .json_lines(io::empty(), |_| panic!())
            .unwrap(),
        empty
    );
    assert_eq!(from_slice::<bool>(b"[]").unwrap().statistics(), empty);
}

#[test]
fn failed_reads_are_fatal() {
    struct Broken;
    impl Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("stopped"))
        }
    }
    assert!(Stream::<u8>::new()
        .json_lines(BufReader::new(Broken), |_| panic!())
        .is_err());
    let err = Stream::<u8>::new().array(Broken, |_| panic!()).unwrap_err();
    assert_eq!(err.kind, Kind::Io);
}

#[test]
fn large_generated_input_is_consumed_incrementally() {
    let mut count = 0;
    let mut source = (0..20_000).flat_map(|_| b"1\n".iter().copied());
    struct Generated<'a>(&'a mut dyn Iterator<Item = u8>);
    impl Read for Generated<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut n = 0;
            for (target, value) in buf.iter_mut().zip(&mut self.0) {
                *target = value;
                n += 1;
            }
            Ok(n)
        }
    }
    let stats = Stream::<u8>::new()
        .json_lines(BufReader::new(Generated(&mut source)), |r| {
            assert_eq!(r.unwrap().index, count);
            count += 1;
        })
        .unwrap();
    assert_eq!(stats.accepted, 20_000);
    assert_eq!(stats.acceptance_rate(), Some(1.0));
}
