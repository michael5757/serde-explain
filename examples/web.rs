//! Run with cargo run --example web --features axum,actix-web
//! Builds both routes without opening a network socket.
use serde::Deserialize;
use serde_explain::web::{batch, BatchError};

#[derive(Deserialize)]
struct Order {
    count: u32,
}

async fn axum_orders(body: axum::body::Bytes) -> Result<axum::Json<usize>, BatchError> {
    let report = serde_explain::from_slice::<Order>(&body)?.validate_with(|row, e| {
        if row.count == 0 {
            e.out_of_range("count", "must be positive");
        }
    });
    Ok(axum::Json(report.require_all()?.len()))
}

async fn actix_orders(
    body: actix_web::web::Bytes,
) -> Result<actix_web::web::Json<usize>, BatchError> {
    Ok(actix_web::web::Json(batch::<Order>(&body)?.len()))
}

fn main() {
    let _: axum::Router = axum::Router::new().route("/orders", axum::routing::post(axum_orders));
    let _app = actix_web::App::new().route("/orders", actix_web::web::post().to(actix_orders));
    println!("Registered POST /orders for both frameworks");
}
