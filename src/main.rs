mod city;
mod hub;
mod protocol;
mod session;
mod ticket;

use std::time::{Duration, Instant};

use axum::extract::ws::WebSocketUpgrade;
use axum::extract::State;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;

use hub::Hub;
use session::MAX_MSG;

#[tokio::main]
async fn main() {
    let port = std::env::var("PORT").unwrap_or_else(|_| "8787".into());
    let public_pem = std::env::var("TICKET_PUBLIC_KEY")
        .unwrap_or_default()
        .replace("\\n", "\n");
    let cities = std::env::var("CITIES").unwrap_or_default();
    let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port}"))
        .await
        .expect("port relay tidak bisa dibuka");
    println!("{}", json!({"msg": "relay siap", "port": port, "tiket": !public_pem.is_empty()}));
    axum::serve(listener, app(public_pem, &cities)).await.expect("relay berhenti");
}

fn app(public_pem: String, cities: &str) -> Router {
    let hub = Hub::new(public_pem, cities);
    let sweeper = hub.clone();
    tokio::spawn(async move {
        let mut tick = tokio::time::interval(Duration::from_secs(1));
        loop {
            tick.tick().await;
            sweeper.sweep(Instant::now()).await;
        }
    });
    Router::new()
        .route("/health", get(health))
        .route("/ws", get(ws_upgrade))
        .with_state(hub)
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({"ok": true, "service": "sambasku-relay"}))
}

async fn ws_upgrade(State(hub): State<Hub>, ws: WebSocketUpgrade) -> impl IntoResponse {
    if hub.sockets_full() {
        return (
            axum::http::StatusCode::SERVICE_UNAVAILABLE,
            "relay penuh",
        )
            .into_response();
    }
    ws.max_message_size(MAX_MSG)
        .max_frame_size(MAX_MSG)
        .on_upgrade(move |socket| session::serve(socket, hub))
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    #[tokio::test]
    async fn health_menjawab_ok() {
        let response = app(String::new(), "")
            .oneshot(Request::get("/health").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), 1024).await.unwrap();
        let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(value, json!({"ok": true, "service": "sambasku-relay"}));
    }
}
