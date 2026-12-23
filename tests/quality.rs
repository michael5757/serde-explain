use serde_explain::{parse_record, Change, Coerced, ErrorCode, Kind, RetryBatch, Schema};
use serde_json::{json, Value};

#[test]
fn typo_is_a_hint_not_a_rewrite() {
    let schema = Schema::infer(&json!({"email":"","count":0}));
    let r = schema
        .batch::<Value>(br#"[{"emial":"private","count":"42"},{"email":"ok","count":1}]"#)
        .unwrap();
    assert_eq!(r.valid()[0].index, 1);
    let errors = r.rejected()[0].errors().collect::<Vec<_>>();
    assert_eq!(errors.len(), 3);
    let typo = errors
        .iter()
        .find(|e| e.code() == ErrorCode::UnknownField)
        .unwrap();
    assert_eq!(typo.pointer, "/0/emial");
    assert_eq!(typo.suggestion(), Some("email"));
    assert!(typo.render("").contains("Did you mean"));
    assert_eq!(r.errors_by_field()["/email"], 1);
    assert_eq!(r.errors_by_code()[&ErrorCode::InvalidType], 1);
    assert_eq!(r.statistics().diagnostics, 3);
    assert_eq!(r.statistics().rejected(), 1);
    assert!(!serde_json::to_string(r.rejected())
        .unwrap()
        .contains("private"));
}

#[test]
fn no_hint_when_ambiguous_or_already_present() {
    for (expected, actual) in [
        (json!({"cat":1,"bat":1}), json!({"hat":1})),
        (json!({"email":1}), json!({"email":1,"emial":1})),
    ] {
        let errors = Schema::infer(&expected).check(&actual);
        let issue = errors
            .iter()
            .find(|e| e.code() == ErrorCode::UnknownField)
            .unwrap();
        assert_eq!(issue.suggestion(), None);
    }
}

#[test]
fn nested_diffs_include_type_requirement_and_escaped_keys() {
    let old = Schema::infer(&json!({"rows":[{"a/b":1,"x":1,"y":1}]}));
    let new = Schema::infer(&json!({"rows":[{"a/b":"hi","y":2,"z":3},{"a/b":"ok","z":4}]}));
    let diff = old.diff(&new);
    assert_eq!(diff.len(), 4);
    assert!(diff.contains(&Change::Types {
        path: "/rows/*/a~1b".into(),
        before: vec!["integer".into()],
        after: vec!["string".into()]
    }));
    assert!(diff.contains(&Change::Removed {
        path: "/rows/*/x".into()
    }));
    assert!(diff.contains(&Change::Added {
        path: "/rows/*/z".into()
    }));
    assert!(diff.contains(&Change::Required {
        path: "/rows/*/y".into(),
        required: false
    }));
    let snapshot = serde_json::to_string(&new).unwrap();
    assert!(!snapshot.contains("\"hi\""));
    assert_eq!(serde_json::from_str::<Schema>(&snapshot).unwrap(), new);
    assert!(new.diff(&new).is_empty());
}

#[test]
fn observe_merges_optional_keys_and_scalar_types() {
    let mut schema = Schema::infer(&json!({"a":1,"b":true}));
    schema.observe(&json!({"a":null}));
    assert!(schema.check(&json!({"a":null,"b":false})).is_empty());
    assert!(schema.check(&json!({"a":123})).is_empty());
    assert_eq!(schema.check(&json!({}))[0].code(), ErrorCode::MissingField);
}

#[test]
fn codes_and_caret_do_not_depend_on_decoder_wording() {
    let err = parse_record::<Vec<u8>>(b"[1,\n true]").unwrap_err();
    assert_eq!(err.code().as_str(), "SE002");
    assert!(err.render("[1,\n true]").contains('^'));
    assert_eq!(
        parse_record::<u8>(b"").unwrap_err().code(),
        ErrorCode::Syntax
    );
    assert_eq!(
        serde_json::to_string(&ErrorCode::UnknownField).unwrap(),
        r#""SE003""#
    );
}

#[test]
fn retry_only_rejected_and_preserve_order() {
    let mut seen = Vec::new();
    let job = RetryBatch::<u8>::from_slice(br#"["7",2,"300",4]"#)
        .unwrap()
        .retry_with(|index, raw| {
            seen.push(index);
            parse_record::<Coerced<u8>>(raw).map(Coerced::into_inner)
        });
    assert_eq!(seen, [0, 2]);
    assert_eq!(job.report().rejected()[0].error.pointer, "/2");
    let final_report = job
        .retry_with(|index, _| {
            assert_eq!(index, 2);
            Ok(8)
        })
        .into_report();
    assert_eq!(
        final_report
            .valid()
            .iter()
            .map(|r| r.value)
            .collect::<Vec<_>>(),
        [7, 2, 8, 4]
    );
    assert_eq!(final_report.total(), 4);
}

#[test]
fn retry_validation_and_borrowed_records() {
    let input = String::from(r#"["x","hello"]"#);
    let job = RetryBatch::<&str>::from_slice(input.as_bytes())
        .unwrap()
        .validate_with(|s, e| {
            if s.len() < 2 {
                e.reject("too short")
            }
        });
    assert_eq!(job.report().rejected()[0].error.kind, Kind::Validation);
    let result = job
        .retry_with(|i, bytes| {
            assert_eq!(i, 0);
            parse_record(bytes)
        })
        .into_report();
    assert_eq!(result.valid()[0].value, "x");
    assert!(RetryBatch::<u8>::from_slice(b"[0,").is_err());
}

#[cfg(feature = "derive")]
#[test]
fn derived_schema_respects_wire_names_and_optional_values() {
    use serde_explain::Explain;
    #[derive(Explain)]
    #[schemars(crate = "serde_explain::schemars")]
    struct User {
        #[serde(rename = "userName")]
        _name: String,
        _age: Option<i32>,
    }
    let shape = Schema::of::<User>().unwrap();
    assert!(shape.check(&json!({"userName":"Bob"})).is_empty());
    assert!(shape
        .check(&json!({"userName":"Bob","_age":null}))
        .is_empty());
    assert_eq!(
        shape.check(&json!({"userNmae":"Bob"}))[0].suggestion(),
        Some("userName")
    );
}
