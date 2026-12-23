#![cfg(feature = "garde")]

use garde::Validate;
use serde::Deserialize;
use serde_explain::{from_str, Kind};

#[derive(Deserialize, Validate)]
struct Item {
    #[garde(length(min = 1))]
    name: String,
    #[garde(range(min = 1))]
    quantity: u32,
}

#[derive(Deserialize, Validate)]
struct Order {
    #[garde(dive)]
    items: Vec<Item>,
}

#[test]
fn nested_failures_share_one_rejection() {
    let report = from_str::<Order>(
        r#"[
        {"items":true},
        {"items":[{"name":"OK","quantity":1},{"name":"","quantity":0}]},
        {"items":[]}
    ]"#,
    )
    .unwrap()
    .validate();
    assert_eq!(report.valid()[0].index, 2);
    assert_eq!(report.rejected().len(), 2);
    assert_eq!(report.rejected()[0].error.kind, Kind::Data);
    let mut paths = report.rejected()[1]
        .errors()
        .map(|e| e.pointer.as_str())
        .collect::<Vec<_>>();
    paths.sort_unstable();
    assert_eq!(paths, ["/1/items/1/name", "/1/items/1/quantity"]);
}

#[test]
fn map_keys_are_not_split_on_dots() {
    let report = from_str::<std::collections::BTreeMap<String, Item>>(
        r#"[{"a.b/~":{"name":"","quantity":1}}]"#,
    )
    .unwrap()
    .validate();
    assert_eq!(report.rejected()[0].error.pointer, "/0/a.b~1~0/name");
}

#[test]
fn context_can_change_between_imports() {
    struct Limits {
        max: u32,
    }
    #[derive(Deserialize, Validate)]
    #[garde(context(Limits as ctx))]
    struct Row {
        #[garde(range(max=ctx.max))]
        count: u32,
    }
    let input = r#"[{"count":3}]"#;
    for (max, accepted) in [(2, 0), (3, 1)] {
        let report = from_str::<Row>(input)
            .unwrap()
            .validate_with_context(&Limits { max });
        assert_eq!(report.valid().len(), accepted);
    }
}
