use serde::Deserialize;
use serde_explain::{from_str, parse_record, Coerced, Kind};

#[cfg(feature = "garde")]
#[test]
fn garde_checks_the_converted_scalar() {
    use garde::Validate;
    #[derive(Deserialize, Validate)]
    struct Stock {
        #[serde(deserialize_with = "serde_explain::coerce")]
        #[garde(range(min = 1))]
        units: u8,
    }
    let report = from_str::<Stock>(r#"[{"units":"4"},{"units":"0"},{"units":"999"}]"#)
        .unwrap()
        .validate();
    assert_eq!(report.valid()[0].value.units, 4);
    assert_eq!(report.rejected()[0].error.kind, Kind::Validation);
    assert_eq!(report.rejected()[1].error.kind, Kind::Data);
}

#[test]
fn rejects_non_scalar_input_and_double_encoding() {
    let report = from_str::<Coerced<u32>>(r#"[null,{},[1],true,"null","\"4\"","4"]"#).unwrap();
    assert_eq!(report.rejected().len(), 6);
    assert_eq!(report.valid()[0].index, 6);
    assert_eq!(report.valid()[0].value, Coerced::Converted(4));
}

#[derive(Debug, Deserialize)]
struct Row {
    id: u32,
    #[serde(deserialize_with = "serde_explain::coerce")]
    enabled: bool,
    count: Coerced<u8>,
}

#[test]
fn only_selected_fields_accept_strings() {
    let report = from_str::<Row>(
        r#"[
        {"id":1,"enabled":"false","count":"2"},
        {"id":"2","enabled":true,"count":3},
        {"id":3,"enabled":"yes","count":4},
        {"id":4,"enabled":true,"count":"256"},
        {"id":5,"enabled":true,"count":1}
    ]"#,
    )
    .unwrap();
    let rows = report.valid();
    assert_eq!(rows.len(), 2);
    assert!(!rows[0].value.enabled);
    assert_eq!(rows[0].value.count, Coerced::Converted(2));
    assert_eq!(rows[1].value.id, 5);
    assert_eq!(rows[1].value.count, Coerced::Native(1));
    assert_eq!(
        report
            .rejected()
            .iter()
            .map(|r| r.error.pointer.as_str())
            .collect::<Vec<_>>(),
        ["/1/id", "/2/enabled", "/3/count"]
    );
}

#[test]
fn integer_strings_are_strict() {
    for s in [
        "", " 2", "2 ", "+2", "00", "01", "2.0", "1e2", "0xff", "1_000", "1,000", "-1", "256",
        "true", "null", "１２", "2 3",
    ] {
        let value = serde_json::to_vec(s).unwrap();
        let err = parse_record::<Coerced<u8>>(&value).unwrap_err();
        assert_eq!(err.kind, Kind::Data, "{s}");
    }
}

#[test]
fn integer_boundaries_do_not_pass_through_floats() {
    macro_rules! boundaries {
        ($($ty:ty),+) => {$(
            for n in [<$ty>::MIN, <$ty>::MAX] {
                let input = format!("[{n},\"{n}\"]");
                let values=parse_record::<Vec<Coerced<$ty>>>(input.as_bytes()).unwrap();
                assert_eq!(values,[Coerced::Native(n),Coerced::Converted(n)]);
            }
        )+};
    }
    boundaries!(u8, u16, u32, u64, u128, usize, i8, i16, i32, i64, i128, isize);
    assert!(
        parse_record::<Coerced<u128>>(br#""340282366920938463463374607431768211456""#).is_err()
    );
}

#[test]
fn booleans_require_exact_spelling() {
    let report = from_str::<Coerced<bool>>(
        r#"[true,"false","true",false,"TRUE"," False",0,1,"0","on",null]"#,
    )
    .unwrap();
    assert_eq!(report.valid().len(), 4);
    assert_eq!(report.valid()[1].value, Coerced::Converted(false));
    assert_eq!(report.valid()[2].value, Coerced::Converted(true));
    assert_eq!(report.rejected().len(), 7);
}

#[test]
fn floating_point_checks_range_and_syntax() {
    let values = from_str::<Coerced<f32>>(
        r#"["-1.25","2e2",0,"-0.0","0e-20","NaN","inf","1e39","1e-60","1.","+1",".1","03"]"#,
    )
    .unwrap();
    assert_eq!(values.valid().len(), 5);
    assert_eq!(values.valid()[1].value.into_inner(), 200.0);
    assert!(values.valid()[3].value.into_inner().is_sign_negative());
    for invalid in [r#""1e500""#, r#""1e-500""#, "1e500", "1e-500"] {
        assert!(parse_record::<Coerced<f64>>(invalid.as_bytes()).is_err());
    }
}

#[test]
fn nullable_lists_and_escaped_strings_keep_origin_in_memory() {
    let list = parse_record::<Vec<Option<Coerced<u32>>>>(br#"[null,"\u0031",2]"#).unwrap();
    assert_eq!(list[0], None);
    assert!(list[1].unwrap().was_converted());
    assert!(!list[2].unwrap().was_converted());
    assert_eq!(serde_json::to_string(&list).unwrap(), "[null,1,2]");
}

#[test]
fn validation_only_visits_successfully_decoded_values() {
    let report = from_str::<Coerced<u8>>(r#"["0","secret",2]"#)
        .unwrap()
        .validate_with(|n, e| {
            if *n.as_ref() == 0 {
                e.reject("positive only")
            }
        });
    assert_eq!(report.valid()[0].index, 2);
    assert_eq!(report.rejected()[0].error.kind, Kind::Validation);
    assert_eq!(report.rejected()[1].error.kind, Kind::Data);
    assert!(!report.rejected()[1].error.detail().contains("secret"));
}

#[test]
fn nested_errors_keep_paths_and_do_not_salvage_broken_json() {
    let err = parse_record::<Vec<Vec<Coerced<i16>>>>(br#"[["2","x"]]"#).unwrap_err();
    assert_eq!(err.pointer, "/0/1");
    assert!(from_str::<Coerced<i16>>(r#"["2","3",]"#).is_err());
}
