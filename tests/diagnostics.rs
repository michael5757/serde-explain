use serde::Deserialize;
use serde_explain::{from_str, parse_record, Kind};
use serde_json::{json, Value};
use std::collections::BTreeMap;

#[derive(Debug, Deserialize, PartialEq)]
struct Order {
    quantities: Vec<u32>,
}

#[test]
fn nested_element_pointer_resolves_in_original_document() {
    let input = r#"[{"quantities":[2,3]},{"quantities":[0,"invalid",false]}]"#;
    let report = from_str::<Order>(input).unwrap();
    assert_eq!(report.rejected().len(), 1);
    let error = &report.rejected()[0].error;
    assert_eq!(error.pointer, "/1/quantities/1");
    let doc: Value = serde_json::from_str(input).unwrap();
    assert_eq!(doc.pointer(&error.pointer), Some(&json!("invalid")));
}

#[test]
fn missing_field_points_to_containing_object() {
    let error = parse_record::<Vec<Order>>(br#"[{}]"#).unwrap_err();
    assert_eq!(error.pointer, "/0");
    assert!(error.detail().contains("missing field"));
    assert!(error.detail().contains("quantities"));
}

#[test]
fn json_pointer_escapes_keys_and_keeps_empty_segments() {
    let err = parse_record::<BTreeMap<String, BTreeMap<String, bool>>>(br#"{"a/b~c":{"":0}}"#)
        .unwrap_err();
    assert_eq!(err.pointer, "/a~1b~0c/");
}

#[test]
fn record_positions_are_relative_to_the_record() {
    let input = "[\n  1,\n  {\n    \"quantities\": [false]\n  }\n]";
    let report = from_str::<Order>(input).unwrap();
    let err = &report.rejected()[1].error;
    assert_eq!(err.line, 2);
    assert!(err.column > 0);
    assert_eq!(err.pointer, "/1/quantities/0");
}

#[test]
fn details_are_opt_in() {
    let report = from_str::<u32>(r#"["sensitive-value"]"#).unwrap();
    let err = &report.rejected()[0].error;
    assert!(err.detail().contains("sensitive-value"));
    assert!(!err.to_string().contains("sensitive-value"));
    assert!(!format!("{err:?}").contains("sensitive-value"));
    let serialized = serde_json::to_value(&report).unwrap();
    assert_eq!(
        serialized["rejected"][0]["error"],
        json!({
            "kind":"data","pointer":"/0","line":err.line,"column":err.column
        })
    );
    assert!(!serialized.to_string().contains("sensitive-value"));
}

#[test]
fn single_record_requires_complete_input() {
    let err = parse_record::<u8>(b"1 2").unwrap_err();
    assert_eq!(err.kind, Kind::Syntax);
    assert_eq!(err.pointer, "");
    assert_eq!(parse_record::<&str>(br#""ok"   "#).unwrap(), "ok");
    assert_eq!(
        parse_record::<Order>(br#"{"quantities":[2]}"#)
            .unwrap()
            .quantities,
        vec![2]
    );
}

#[test]
fn custom_deserialization_errors_keep_their_location() {
    #[derive(Debug, Deserialize)]
    #[serde(try_from = "i32")]
    struct Positive;
    impl TryFrom<i32> for Positive {
        type Error = &'static str;
        fn try_from(value: i32) -> Result<Self, Self::Error> {
            (value > 0).then_some(Self).ok_or("must be positive")
        }
    }
    let report = from_str::<Vec<Positive>>("[[3,0],[2]]").unwrap();
    let err = &report.rejected()[0].error;
    assert_eq!(err.pointer, "/0/1");
    assert!(err.detail().contains("must be positive"));
    assert_eq!(report.valid()[0].index, 1);
}
