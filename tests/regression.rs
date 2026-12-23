use serde_explain::{from_str, Coerced, ErrorCode, Kind, RetryBatch, Schema, Stream};
use serde_json::json;

#[test]
fn retry_validation_never_rechecks_accepted_rows() {
    let mut checked = Vec::new();
    let report = RetryBatch::<u8>::from_slice(br#"[1,"0","2","bad"]"#)
        .unwrap()
        .retry_checked(
            |_, raw| Coerced::<u8>::parse(raw).map(Coerced::into_inner),
            |n, e| {
                checked.push(e.index());
                if *n == 0 {
                    e.reject("must be positive");
                }
            },
        )
        .into_report();
    assert_eq!(checked, [1, 2]);
    assert_eq!(report.rejected()[0].error.pointer, "/1");
    assert_eq!(report.rejected()[0].error.kind, Kind::Validation);
    assert_eq!(report.rejected()[1].error.code(), ErrorCode::Conversion);
    assert_eq!(report.valid()[1].index, 2);
}

#[test]
fn aggregate_codes_and_order_ties() {
    let r = from_str::<u32>("[1,2]").unwrap().validate_with(|n, e| {
        e.out_of_range("qty", "too low");
        if *n == 1 {
            e.invalid_format("ref", "bad reference");
            e.field("active", "expected true");
        }
    });
    assert_eq!(r.errors_by_kind()[&Kind::Validation], 4);
    assert_eq!(r.errors_by_code()[&ErrorCode::OutOfRange], 2);
    assert_eq!(r.errors_by_code()[&ErrorCode::InvalidFormat], 1);
    assert_eq!(r.most_common_errors(2), [("/qty", 2), ("/active", 1)]);
    assert!(r.most_common_errors(0).is_empty());
    assert_eq!(
        Coerced::<u8>::parse(br#""500""#).unwrap_err().code(),
        ErrorCode::Conversion
    );
    assert_eq!(
        Coerced::<u8>::parse(b"[").unwrap_err().code(),
        ErrorCode::Syntax
    );
}

#[test]
fn json_lines_matches_the_framed_path() {
    let inputs = [
        "",
        "1",
        "-2",
        "null",
        "true",
        "false",
        "[",
        r#"{"a":2}"#,
        "{bad",
        "1 2",
        "1e999",
        "\u{0000}",
        r#""oops""#,
        "3 ",
    ];
    for input in inputs {
        let data = format!("{input}\n");
        let fast = Stream::<u8>::new()
            .json_lines(data.as_bytes(), |_| {})
            .unwrap();
        let framed = Stream::with_decoder(|bytes| serde_explain::parse_record::<u8>(bytes))
            .json_lines(data.as_bytes(), |_| {})
            .unwrap();
        assert_eq!(fast, framed, "{input:?}");
    }
}

#[test]
fn every_partition_retries_only_the_failed_positions() {
    for mask in 0u32..256 {
        let input = serde_json::to_vec(
            &(0..8)
                .map(|i| {
                    if mask & (1 << i) == 0 {
                        json!(i)
                    } else {
                        json!(i.to_string())
                    }
                })
                .collect::<Vec<_>>(),
        )
        .unwrap();
        let mut calls = 0;
        let report = RetryBatch::<u32>::from_slice(&input)
            .unwrap()
            .retry_with(|_, raw| {
                calls += 1;
                Coerced::<u32>::parse(raw).map(Coerced::into_inner)
            })
            .into_report();
        assert_eq!(calls, mask.count_ones());
        assert_eq!(report.valid().len(), 8);
        for (i, row) in report.valid().iter().enumerate() {
            assert_eq!((row.index, row.value), (i, i as u32));
        }
    }
}

#[test]
fn shape_checks_are_compatible_with_documented_samples() {
    let samples = [
        json!({"a":"a","items":[null,1,2]}),
        json!({"a":3,"extra":null,"items":[]}),
        json!({"a":true,"items":[{"n":1}]}),
    ];
    let mut shape = Schema::default();
    for sample in &samples {
        shape.observe(sample);
    }
    for sample in &samples {
        assert!(shape.check(sample).is_empty());
    }
}

#[test]
fn nested_suggestions_escape_pointers() {
    let shape = Schema::infer(&json!({"a/b":[{"title":""}]}));
    let errors = shape.check(&json!({"a/b":[{"tilte":"Book"}]}));
    assert_eq!(errors[0].pointer, "/a~1b/0/tilte");
    assert_eq!(errors[0].suggestion(), Some("title"));
}

#[cfg(feature = "derive")]
#[test]
fn unsupported_schema_returns_an_error() {
    use serde_explain::Explain;
    #[derive(Explain)]
    #[schemars(crate = "serde_explain::schemars")]
    struct Recursive {
        _next: Vec<Recursive>,
    }
    assert!(Schema::of::<Recursive>().is_err());
}
