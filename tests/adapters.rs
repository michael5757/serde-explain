#![cfg(any(
    feature = "csv",
    feature = "yaml",
    feature = "toml",
    feature = "axum",
    feature = "actix-web"
))]
use serde::Deserialize;

#[derive(Debug, Deserialize, PartialEq)]
struct Row {
    qty: u16,
}

#[cfg(any(feature = "csv", feature = "yaml", feature = "toml"))]
fn check(r: serde_explain::Report<Row>) {
    assert_eq!(r.total(), 3);
    assert_eq!(r.valid()[1].index, 2);
    assert_eq!(r.valid()[1].value.qty, 3);
    assert_eq!(r.rejected()[0].error.pointer, "/1/qty");
}

#[cfg(feature = "csv")]
#[test]
fn csv_header_and_row_errors() {
    use serde_explain::formats::csv;
    check(csv("qty\r\n2\r\nbad\r\n3".as_bytes()).unwrap());
    let e = csv::<Row>("qty,qty\n2,3".as_bytes()).unwrap_err();
    assert_eq!(e.code().as_str(), "SE009");
    assert!(csv::<Row>("".as_bytes()).is_err());
    let r = csv::<Row>("qty,note\n1,\"a\nb\"\n2\n3,c".as_bytes()).unwrap();
    assert_eq!(r.statistics().syntax_errors, 1);
    assert_eq!(r.valid()[1].index, 2);
}

#[cfg(feature = "yaml")]
#[test]
fn yaml_document_and_row_errors() {
    use serde_explain::formats::yaml;
    check(yaml("- qty: 2\n- qty: bad\n- qty: 3").unwrap());
    assert!(yaml::<Row>("qty: 1").is_err());
    assert!(yaml::<Row>("[{}").is_err());
    assert_eq!(yaml::<Row>("[]").unwrap().total(), 0);
}

#[cfg(feature = "toml")]
#[test]
fn toml_document_and_row_errors() {
    use serde_explain::formats::toml;
    check(
        toml(
            "[[rows]]\nqty=2\n[[rows]]\nqty='bad'\n[[rows]]\nqty=3",
            "rows",
        )
        .unwrap(),
    );
    assert!(toml::<Row>("bad =", "rows").is_err());
    assert_eq!(
        toml::<Row>("other = 3", "rows")
            .unwrap_err()
            .code()
            .as_str(),
        "SE001"
    );
    assert!(toml::<Row>("rows = 3", "rows").is_err());
}

#[cfg(any(feature = "axum", feature = "actix-web"))]
#[test]
fn web_rejects_partial_imports_without_values() {
    use serde_explain::web::batch;
    assert_eq!(batch::<Row>(br#"[{"qty":2}]"#).unwrap(), [Row { qty: 2 }]);
    let err = batch::<Row>(br#"[{"qty":1},{"qty":"private"},{}]"#).unwrap_err();
    assert_eq!(
        serde_json::to_value(&err).unwrap(),
        serde_json::json!({"index":1,"rejected":2,"code":"SE002","status":422})
    );
    assert_eq!(batch::<Row>(b"[").unwrap_err().status, 400);
    let err = serde_explain::from_str::<u8>("[0]")
        .unwrap()
        .validate_with(|_, e| e.reject("private"))
        .require_all()
        .unwrap_err();
    assert_eq!(err.code.as_str(), "SE007");
}

#[cfg(feature = "axum")]
#[test]
fn axum_route_accepts_handler() {
    use axum::{body::Bytes, response::IntoResponse, routing::post, Json, Router};
    use serde_explain::web::{batch, BatchError};
    async fn handler(body: Bytes) -> Result<Json<usize>, BatchError> {
        Ok(Json(batch::<Row>(&body)?.len()))
    }
    let _: Router = Router::new().route("/rows", post(handler));
    let response = batch::<Row>(b"[null]").unwrap_err().into_response();
    assert_eq!(response.status(), 422);
    assert_eq!(response.headers()["content-type"], "application/json");
}

#[cfg(feature = "actix-web")]
#[test]
fn actix_route_returns_json() {
    use actix_web::{web, App, ResponseError};
    use serde_explain::web::{batch, BatchError};
    async fn handler(body: web::Bytes) -> Result<web::Json<usize>, BatchError> {
        Ok(web::Json(batch::<Row>(&body)?.len()))
    }
    let _app = App::new().route("/rows", web::post().to(handler));
    let response = batch::<Row>(b"{").unwrap_err().error_response();
    assert_eq!(response.status(), 400);
    assert_eq!(
        response.headers().get("content-type").unwrap(),
        "application/json"
    );
}
