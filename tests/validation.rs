use serde_explain::{from_str, Kind};
use serde_json::json;

#[test]
fn mixed_failures_keep_original_order() {
    let mut seen = vec![];
    let report = from_str::<u8>(r#"[0,"x",4,0,null,8]"#)
        .unwrap()
        .validate_with(|n, errors| {
            seen.push(errors.index());
            if *n == 0 {
                errors.reject("zero");
            }
        });
    assert_eq!(seen, [0, 2, 3, 5]);
    assert_eq!(report.total(), 6);
    assert_eq!(
        report.valid().iter().map(|r| r.index).collect::<Vec<_>>(),
        [2, 5]
    );
    assert_eq!(
        report
            .rejected()
            .iter()
            .map(|r| r.index)
            .collect::<Vec<_>>(),
        [0, 1, 3, 4]
    );
    assert_eq!(report.rejected()[1].error.kind, Kind::Data);
    assert_eq!(report.rejected()[2].error.pointer, "/3");
    assert_eq!(report.rejected()[2].error.kind, Kind::Validation);
}

#[test]
fn multiple_rules_count_once_and_messages_are_private() {
    let report = from_str::<u8>("[4]").unwrap().validate_with(|_, e| {
        e.field("a/b", "secret one");
        e.at(["nested", "0", "~key"], "secret two");
        e.field("", "secret three");
    });
    assert_eq!(report.total(), 1);
    let row = &report.rejected()[0];
    assert_eq!(
        row.errors().map(|e| e.pointer.as_str()).collect::<Vec<_>>(),
        ["/0/a~1b", "/0/nested/0/~0key", "/0/"]
    );
    assert_eq!(row.error.related()[0].detail(), "secret two");
    assert_eq!((row.error.line, row.error.column), (0, 0));
    assert!(!format!("{row:?}").contains("secret"));
    let serialized = json!(row);
    assert!(!serialized.to_string().contains("secret"));
    assert_eq!(serialized["error"]["kind"], "validation");
    assert_eq!(serialized["error"]["related"][1]["pointer"], "/0/");
}

#[test]
fn chained_checks_only_apply_to_survivors_and_can_borrow() {
    let input = String::from(r#"["a","bb","cc"]"#);
    let mut seen = Vec::new();
    let report = from_str::<&str>(&input)
        .unwrap()
        .validate_with(|s, e| {
            if s.len() < 2 {
                e.reject("too short");
            }
        })
        .validate_with(|s, e| {
            seen.push(*s);
            if *s == "bb" {
                e.reject("taken");
            }
        });
    assert_eq!(seen, ["bb", "cc"]);
    assert_eq!(report.valid()[0].value, "cc");
    assert_eq!(report.rejected().len(), 2);
    assert!(json!(report.rejected()[0])["error"]
        .get("related")
        .is_none());
}

#[test]
fn no_decoded_rows_never_calls_rules() {
    for data in ["[]", "[null,false]"] {
        let report = from_str::<u8>(data)
            .unwrap()
            .validate_with(|_, _| panic!("unexpected check"));
        assert!(report.valid().is_empty());
    }
}

#[test]
fn validation_is_opt_in() {
    let report = from_str::<i32>("[-1,0,1]").unwrap();
    assert_eq!(report.valid().len(), 3);
    let before = json!(report);
    assert_eq!(json!(report.validate_with(|_, _| {})), before);
}
