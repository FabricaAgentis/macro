use std::sync::{Arc, Mutex};

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Json, Router};
use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::json;
use tokio::net::TcpListener;

use crate::domain::microsoft::token::MicrosoftRefreshToken;
use crate::microsoft_token_cipher::{
    EnvelopeMicrosoftTokenCipher, MicrosoftTokenCipher, OpenBaoDataKeyProvider,
};

static ENV_LOCK: Mutex<()> = Mutex::new(());

fn env_lock() -> std::sync::MutexGuard<'static, ()> {
    ENV_LOCK.lock().unwrap_or_else(|error| error.into_inner())
}

fn set_var(key: &str, value: &str) {
    // SAFETY: held under ENV_LOCK; integration test does not run env-mutating tests in parallel on these keys.
    unsafe { std::env::set_var(key, value) }
}

fn remove_var(key: &str) {
    unsafe { std::env::remove_var(key) }
}

#[derive(Clone, Default)]
struct Captured {
    contexts: Arc<Mutex<Vec<String>>>,
}

async fn datakey_handler(
    State(captured): State<Captured>,
    _headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> Json<serde_json::Value> {
    if let Some(context) = body.get("context").and_then(|value| value.as_str()) {
        captured.contexts.lock().unwrap().push(context.to_owned());
    }
    Json(json!({
        "data": {
            "plaintext": STANDARD.encode([0x22; 32]),
            "ciphertext": "vault:v1:envelope-dek"
        }
    }))
}

async fn decrypt_handler(
    State(captured): State<Captured>,
    _headers: HeaderMap,
    Json(body): Json<serde_json::Value>,
) -> (StatusCode, Json<serde_json::Value>) {
    if let Some(context) = body.get("context").and_then(|value| value.as_str()) {
        captured.contexts.lock().unwrap().push(context.to_owned());
    }
    (
        StatusCode::OK,
        Json(json!({
            "data": {
                "plaintext": STANDARD.encode([0x22; 32])
            }
        })),
    )
}

async fn spawn(address_slot: &mut Option<String>, captured: Captured) {
    let app = Router::new()
        .route(
            "/v1/transit/datakey/plaintext/{key}",
            post(datakey_handler),
        )
        .route("/v1/transit/decrypt/{key}", post(decrypt_handler))
        .with_state(captured);
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    *address_slot = Some(format!("http://{addr}"));
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
}

#[tokio::test]
async fn microsoft_token_openbao_envelope_round_trips() {
    let captured = Captured::default();
    let mut address = None;
    spawn(&mut address, captured).await;
    let address = address.unwrap();
    let _guard = env_lock();
    set_var("MACRO_KMS_PROVIDER", "openbao");
    set_var("OPENBAO_ADDRESS", &address);
    set_var("OPENBAO_TRANSIT_TOKEN", "test-token");
    remove_var("OPENBAO_TRANSIT_TOKEN_FILE");
    let openbao = macro_kms::openbao_envelope(
        "MICROSOFT_TOKEN_TRANSIT_KEY",
        macro_kms::keys::MICROSOFT_TOKEN,
    )
    .unwrap();
    let cipher = EnvelopeMicrosoftTokenCipher::new(OpenBaoDataKeyProvider::new(openbao));
    let encrypted = cipher
        .encrypt(
            "fa-user-1",
            "user@example.com",
            MicrosoftRefreshToken::new("refresh-token-value".to_owned()),
        )
        .await
        .expect("encrypts");
    assert!(encrypted.kms_key_id.starts_with("openbao:transit/"));
    let decrypted = cipher
        .decrypt("fa-user-1", "user@example.com", &encrypted)
        .await
        .expect("decrypts");
    assert_eq!(decrypted.as_str(), "refresh-token-value");
    remove_var("MACRO_KMS_PROVIDER");
    remove_var("OPENBAO_ADDRESS");
    remove_var("OPENBAO_TRANSIT_TOKEN");
}