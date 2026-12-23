use serde::Deserialize;
use serde_explain::{from_slice_with, untagged, Diagnostic, Kind, Stream};

#[derive(Debug, Deserialize, PartialEq)]
struct Card {
    amounts: Vec<u32>,
}
#[derive(Debug, Deserialize, PartialEq)]
struct Transfer {
    account: String,
}
#[derive(Debug, PartialEq)]
enum Payment {
    Card(Card),
    Transfer(Transfer),
}

fn payment(bytes: &[u8]) -> Result<Payment, Diagnostic> {
    untagged(bytes, "Card", Payment::Card)
        .or_variant("Transfer", Payment::Transfer)
        .finish()
}

#[test]
fn first_match_wins_and_later_matches_recover() {
    assert_eq!(
        payment(br#"{"amounts":[1],"account":"ok"}"#).unwrap(),
        Payment::Card(Card { amounts: vec![1] })
    );
    assert_eq!(
        payment(br#"{"account":"ok"}"#).unwrap(),
        Payment::Transfer(Transfer {
            account: "ok".into()
        })
    );
}

#[test]
fn borrowed_payloads_can_outlive_the_builder() {
    let input = String::from(r#""borrowed""#);
    let output = untagged(input.as_bytes(), "Text", |s: &str| s)
        .or_variant("Other", |_: String| panic!("already matched"))
        .finish()
        .unwrap();
    assert_eq!(output, "borrowed");
}

#[test]
fn every_candidate_has_its_own_label_and_pointer() {
    let data = br#"[{"amounts":[1]},{"amounts":[1,"private"],"account":5}]"#;
    let batch = from_slice_with(data, payment).unwrap();
    let row = &batch.rejected()[0];
    let errors = row
        .errors()
        .map(|e| (e.variant, e.pointer.as_str()))
        .collect::<Vec<_>>();
    assert_eq!(
        errors,
        [
            (Some("Card"), "/1/amounts/1"),
            (Some("Transfer"), "/1/account")
        ]
    );
    assert!(row.error.detail().contains("private"));
    let json = serde_json::to_string(row).unwrap();
    assert!(json.contains("Transfer"));
    assert!(!json.contains("private"));
    let stats = batch.statistics();
    assert_eq!(
        (stats.total(), stats.data_errors, stats.diagnostics),
        (2, 1, 2)
    );
    let streamed = Stream::with_decoder(payment)
        .array(&data[..], |result| {
            if let Err(rejection) = result {
                assert_eq!(serde_json::to_string(&rejection).unwrap(), json);
            }
        })
        .unwrap();
    assert_eq!(stats, streamed);
}

#[test]
fn broken_json_is_not_a_variant_failure() {
    for data in ["{", r#"{"account":"x"} false"#] {
        let err = payment(data.as_bytes()).unwrap_err();
        assert!(matches!(err.kind, Kind::Syntax | Kind::Eof));
        assert!(err.variant.is_none());
        assert!(err.related().is_empty());
    }
}

#[test]
fn missing_fields_and_third_candidate_are_preserved() {
    let err = untagged(b"{}", "Card", Payment::Card)
        .or_variant("Transfer", Payment::Transfer)
        .or_variant("String", |s: String| {
            Payment::Transfer(Transfer { account: s })
        })
        .finish()
        .unwrap_err();
    assert_eq!(err.related().len(), 2);
    assert_eq!(err.related()[1].variant, Some("String"));
    assert_eq!(err.pointer, "");
    assert!(err.detail().contains("amounts"));
    assert!(err.related()[0].detail().contains("account"));
}
