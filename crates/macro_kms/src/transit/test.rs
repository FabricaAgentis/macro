use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use tokio::net::TcpListener;

use crate::config::OpenBaoTransitConfig;
use crate::context::canonical_encryption_context;
use crate::key_id::StoredKeyId;
use crate::transit::error::TransitFailureKind;
use crate::transit::TransitClient;

#[derive(Clone, Default)]
struct Captured {
    contexts: Arc<Mutex<Vec<String>>>,
    status: Arc<Mutex<StatusCode>>,
}

async fn datakey_handler(
    State(captured): State<Captured>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> (StatusCode, Json<serde_json::Value>) {
    assert!(headers.contains_key("x-vault-token"));
    assert!(!headers.contains_key("x-vault-namespace"));
    if let Some(context) = body.get("context").and_then(|value| value.as_str()) {
        captured.contexts.lock().unwrap().push(context.to_owned());
    }
    let status = *captured.status.lock().unwrap();
    if !status.is_success() {
        return (status, Json(json!({ "errors": ["simulated"] })));
    }
    (
        StatusCode::OK,
        Json(json!({
            "data": {
                "plaintext": STANDARD.encode([0x11; 32]),
                "ciphertext": "vault:v1:abc"
            }
        })),
    )
}

async fn decrypt_handler(
    State(captured): State<Captured>,
    headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> (StatusCode, Json<serde_json::Value>) {
    assert!(headers.contains_key("x-vault-token"));
    if let Some(context) = body.get("context").and_then(|value| value.as_str()) {
        captured.contexts.lock().unwrap().push(context.to_owned());
    }
    let status = *captured.status.lock().unwrap();
    if !status.is_success() {
        return (status, Json(json!({ "errors": ["simulated"] })));
    }
    (
        StatusCode::OK,
        Json(json!({
            "data": {
                "plaintext": STANDARD.encode([0x11; 32])
            }
        })),
    )
}

async fn spawn_server(captured: Captured) -> String {
    let app = Router::new()
        .route(
            "/v1/transit/datakey/plaintext/{key}",
            post(datakey_handler),
        )
        .route("/v1/transit/decrypt/{key}", post(decrypt_handler))
        .with_state(captured);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    format!("http://{addr}")
}

fn test_client(address: &str) -> TransitClient {
    std::env::set_var("OPENBAO_ADDRESS", address);
    std::env::set_var("OPENBAO_TRANSIT_TOKEN", "test-token");
    std::env::remove_var("OPENBAO_TRANSIT_TOKEN_FILE");
    std::env::set_var("OPENBAO_TRANSIT_MOUNT", "transit");
    let config = OpenBaoTransitConfig::from_env().unwrap();
    TransitClient::new(config, "macro-microsoft-token".into())
}

#[tokio::test]
async fn datakey_round_trip_uses_canonical_context() {
    let captured = Captured::default();
    let address = spawn_server(captured.clone()).await;
    let client = test_client(&address);
    let context = HashMap::from([("b".into(), "2".into()), ("a".into(), "1".into())]);
    let generated = client.generate_data_key(&context).await.unwrap();
    assert_eq!(generated.plaintext.len(), 32);
    assert_eq!(
        generated.stored_key_id,
        "openbao:transit/macro-microsoft-token"
    );
    let decrypted = client
        .decrypt_data_key(
            &generated.stored_key_id,
            &generated.ciphertext,
            &context,
        )
        .await
        .unwrap();
    assert_eq!(*decrypted, [0x11; 32]);
    let expected_context = canonical_encryption_context(&context);
    assert!(captured
        .contexts
        .lock()
        .unwrap()
        .iter()
        .all(|context| context == &expected_context));
}

#[tokio::test]
async fn legacy_aws_key_id_is_refused() {
    let captured = Captured::default();
    let address = spawn_server(captured).await;
    let client = test_client(&address);
    let error = client
        .decrypt(
            "arn:aws:kms:us-east-1:111122223333:key/abcd",
            b"vault:v1:x",
            &HashMap::new(),
        )
        .await
        .expect_err("legacy aws");
    assert_eq!(error.kind(), TransitFailureKind::Refused);
}

#[tokio::test]
async fn service_unavailable_is_retryable() {
    let captured = Captured {
        status: Arc::new(Mutex::new(StatusCode::SERVICE_UNAVAILABLE)),
        ..Captured::default()
    };
    let address = spawn_server(captured).await;
    let client = test_client(&address);
    let error = client
        .generate_data_key(&HashMap::new())
        .await
        .expect_err("unavailable");
    assert_eq!(error.kind(), TransitFailureKind::Unavailable);
}

#[tokio::test]
async fn bad_request_is_permanent() {
    let captured = Captured {
        status: Arc::new(Mutex::new(StatusCode::BAD_REQUEST)),
        ..Captured::default()
    };
    let address = spawn_server(captured).await;
    let client = test_client(&address);
    let error = client
        .generate_data_key(&HashMap::new())
        .await
        .expect_err("bad request");
    assert_eq!(error.kind(), TransitFailureKind::Refused);
}

#[test]
fn stored_key_id_format_matches_contract() {
    let id = StoredKeyId::new("transit", "macro-mcp-oauth");
    assert_eq!(id.to_string(), "openbao:transit/macro-mcp-oauth");
}