use serde::Deserialize;
use serde_explain::{from_slice, from_str, Kind};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Debug, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Item<'a> {
    name: &'a str,
    count: u8,
}

#[test]
fn mixed_batch_preserves_input_order_and_indices() {
    let input = r#"[
        {"name":"pear","count":2},
        {"name":"apple","count":"3"},
        {"name":"plum","count":0},
        {"name":"lemon","count":-1}
    ]"#;
    let report = from_str::<Item>(input).unwrap();
    assert_eq!(report.total(), 4);
    let (valid, rejected) = report.into_parts();
    assert_eq!(valid.len(), 2);
    assert_eq!(valid[0].index, 0);
    assert_eq!(valid[1].index, 2);
    assert_eq!(
        valid[1].value,
        Item {
            name: "plum",
            count: 0
        }
    );
    assert_eq!(rejected.len(), 2);
    for (failure, index) in rejected.iter().zip([1, 3]) {
        assert_eq!(failure.index, index);
        assert_eq!(failure.error.pointer, format!("/{index}/count"));
        assert_eq!(failure.error.kind, Kind::Data);
    }
}

#[test]
fn empty_and_fully_rejected_arrays_are_reports() {
    let empty = from_str::<u8>("[]").unwrap();
    assert_eq!(empty.total(), 0);
    let bad = from_str::<u8>(r#"[null,false,{},-1,256,"42"]"#).unwrap();
    assert_eq!(bad.total(), 6);
    assert_eq!(bad.rejected().len(), 6);
    assert!(bad.valid().is_empty());
    assert_eq!(bad.rejected()[2].error.pointer, "/2");
}

#[test]
fn accepts_null_for_option_and_full_width_integers() {
    let data = format!("[null,{},-1]", u128::MAX);
    let report = from_slice::<Option<u128>>(data.as_bytes()).unwrap();
    assert_eq!(report.valid()[0].value, None);
    assert_eq!(report.valid()[1].value, Some(u128::MAX));
    assert_eq!(report.rejected()[0].index, 2);
}

#[test]
fn raw_elements_preserve_duplicate_fields_for_serde() {
    let report = from_str::<Item>(r#"[{"name":"a","count":1,"count":2}]"#).unwrap();
    assert!(report.rejected()[0]
        .error
        .detail()
        .contains("duplicate field"));
}

#[test]
fn unknown_fields_respect_the_target_type() {
    let data = r#"[{"name":"a","count":1,"other":true}]"#;
    assert_eq!(from_str::<Item>(data).unwrap().rejected().len(), 1);
    assert_eq!(
        from_str::<serde_json::Value>(data).unwrap().valid().len(),
        1
    );
}

#[test]
fn invalid_documents_are_fatal_even_after_valid_elements() {
    for data in [
        "",
        "[1,",
        "[1,]",
        "[1 2]",
        "[1] [2]",
        "[true, nope]",
        r#"["\q"]"#,
    ] {
        let err = from_str::<u8>(data).unwrap_err();
        assert!(
            matches!(err.kind, Kind::Syntax | Kind::Eof),
            "{data}: {err}"
        );
        assert_eq!(err.pointer, "");
    }
    assert!(from_slice::<String>(b"[\"\xff\"]").is_err());
}

#[test]
fn wrong_root_is_a_document_error() {
    for value in ["null", "true", "42", "{}", r#""hello""#] {
        assert_eq!(from_str::<u32>(value).unwrap_err().kind, Kind::Data);
    }
}

#[test]
fn broken_array_does_not_invoke_user_code() {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    struct Counter;
    impl<'de> Deserialize<'de> for Counter {
        fn deserialize<D: serde::Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
            CALLS.fetch_add(1, Ordering::Relaxed);
            u32::deserialize(de).map(|_| Counter)
        }
    }
    assert!(from_str::<Counter>("[1,2,").is_err());
    assert_eq!(CALLS.load(Ordering::Relaxed), 0);
}

#[test]
fn batch_partition_matches_independent_serde_decodes() {
    let values = [
        "0", "255", "256", "-4", "null", r#""12""#, "[]", "true", "{}",
    ];
    for length in 0..=values.len() {
        let array = format!("[{}]", values[..length].join(","));
        let report = from_str::<u8>(&array).unwrap();
        assert_eq!(report.total(), length);
        let mut valid = report.valid().iter();
        let mut rejected = report.rejected().iter();
        for (i, raw) in values[..length].iter().enumerate() {
            match serde_json::from_str::<u8>(raw) {
                Ok(n) => {
                    let accepted = valid.next().unwrap();
                    assert_eq!((accepted.index, accepted.value), (i, n));
                }
                Err(_) => assert_eq!(rejected.next().unwrap().index, i),
            }
        }
    }
}
