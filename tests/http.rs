//! Exercise the framework services in memory. No TCP listeners.
#[cfg(feature = "axum")]
#[test]
fn axum_requests() {
    use axum::{
        body::{to_bytes, Body, Bytes},
        http::Request,
        routing::post,
        Json, Router,
    };
    use serde_explain::web::{batch, BatchError};
    use tower::ServiceExt;

    async fn endpoint(bytes: Bytes) -> Result<Json<Vec<u32>>, BatchError> {
        Ok(Json(batch(&bytes)?))
    }
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
        .block_on(async {
            let app = Router::new().route("/", post(endpoint));
            for (payload, status) in [("[1,2]", 200), ("[1,", 400), (r#"[1,"private"]"#, 422)] {
                let req = Request::post("/")
                    .header("content-type", "application/json")
                    .body(Body::from(payload))
                    .unwrap();
                let response = app.clone().oneshot(req).await.unwrap();
                assert_eq!(response.status(), status);
                let body = to_bytes(response.into_body(), 1024).await.unwrap();
                check(&body, status);
            }
        });
}

#[cfg(feature = "actix-web")]
#[test]
fn actix_requests() {
    use actix_web::{test, web, App};
    use serde_explain::web::{batch, BatchError};
    async fn endpoint(bytes: web::Bytes) -> Result<web::Json<Vec<u32>>, BatchError> {
        Ok(web::Json(batch(&bytes)?))
    }
    actix_web::rt::System::new().block_on(async {
        let app = test::init_service(App::new().route("/", web::post().to(endpoint))).await;
        for (payload, status) in [("[1,2]", 200), ("[1,", 400), (r#"[1,"private"]"#, 422)] {
            let req = test::TestRequest::post()
                .uri("/")
                .insert_header(("content-type", "application/json"))
                .set_payload(payload)
                .to_request();
            let response = test::call_service(&app, req).await;
            assert_eq!(response.status().as_u16(), status);
            let body = test::read_body(response).await;
            check(&body, status);
        }
    });
}

#[cfg(any(feature = "axum", feature = "actix-web"))]
fn check(body: &[u8], status: u16) {
    use serde_json::json;
    let value: serde_json::Value = serde_json::from_slice(body).unwrap();
    let expected = match status {
        200 => json!([1, 2]),
        400 => json!({"status":400,"code":"SE010","rejected":0,"index":null}),
        _ => json!({"status":422,"code":"SE002","rejected":1,"index":1}),
    };
    assert_eq!(value, expected);
}
