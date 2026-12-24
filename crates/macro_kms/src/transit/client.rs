use std::collections::HashMap;
use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::Client;
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::config::OpenBaoTransitConfig;
use crate::context::canonical_encryption_context;
use crate::key_id::{StoredKeyId, StoredKeyIdError};
use crate::transit::error::{TransitCallError, TransitFailureKind};

#[derive(Clone)]
pub struct TransitClient {
    http: Client,
    config: OpenBaoTransitConfig,
    key_name: String,
}

#[derive(Debug, Deserialize)]
struct VaultResponse<T> {
    data: T,
}

#[derive(Debug, Deserialize)]
struct DataKeyPlaintextResponse {
    plaintext: String,
    ciphertext: String,
}

#[derive(Debug, Deserialize)]
struct SingleCiphertextResponse {
    ciphertext: String,
}

#[derive(Debug, Deserialize)]
struct SinglePlaintextResponse {
    plaintext: String,
}

pub struct GeneratedTransitDataKey {
    pub plaintext: Zeroizing<Vec<u8>>,
    pub ciphertext: Vec<u8>,
    pub stored_key_id: String,
}

impl std::fmt::Debug for GeneratedTransitDataKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("GeneratedTransitDataKey")
            .field("stored_key_id", &self.stored_key_id)
            .finish_non_exhaustive()
    }
}

impl TransitClient {
    pub fn new(config: OpenBaoTransitConfig, key_name: String) -> Self {
        let http = Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("reqwest default client config is valid");
        Self {
            http,
            config,
            key_name,
        }
    }

    pub fn stored_key_id(&self) -> String {
        StoredKeyId::new(&self.config.mount, &self.key_name).to_string()
    }

    fn token(&self) -> Result<Zeroizing<String>, TransitCallError> {
        self.config
            .read_token()
            .map_err(|_| TransitCallError::refused())
    }

    async fn post_json<Request: serde::Serialize, Response: for<'de> Deserialize<'de>>(
        &self,
        path: &str,
        body: &Request,
    ) -> Result<Response, TransitCallError> {
        let token = self.token()?;
        let url = format!(
            "{}/v1/{}/{}",
            self.config.address.trim_end_matches('/'),
            self.config.mount,
            path
        );
        let response = self
            .http
            .post(url)
            .header("X-Vault-Token", token.as_str())
            .json(body)
            .send()
            .await
            .map_err(|_| TransitCallError::unavailable())?;
        let status = response.status();
        if !status.is_success() {
            return Err(TransitCallError::from_http_status(status));
        }
        let envelope = response
            .json::<VaultResponse<Response>>()
            .await
            .map_err(|_| TransitCallError::refused())?;
        Ok(envelope.data)
    }

    pub async fn generate_data_key(
        &self,
        encryption_context: &HashMap<String, String>,
    ) -> Result<GeneratedTransitDataKey, TransitCallError> {
        #[derive(serde::Serialize)]
        struct Body<'a> {
            bits: u16,
            context: &'a str,
        }
        let context = canonical_encryption_context(encryption_context);
        let data = self
            .post_json::<_, DataKeyPlaintextResponse>(
                &format!("datakey/plaintext/{}", self.key_name),
                &Body {
                    bits: 256,
                    context: &context,
                },
            )
            .await?;
        let plaintext = STANDARD
            .decode(data.plaintext.trim())
            .map_err(|_| TransitCallError::refused())?;
        if plaintext.len() != 32 {
            return Err(TransitCallError::refused());
        }
        Ok(GeneratedTransitDataKey {
            plaintext: Zeroizing::new(plaintext),
            ciphertext: data.ciphertext.into_bytes(),
            stored_key_id: self.stored_key_id(),
        })
    }

    pub async fn decrypt_data_key(
        &self,
        stored_key_id: &str,
        ciphertext: &[u8],
        encryption_context: &HashMap<String, String>,
    ) -> Result<Zeroizing<Vec<u8>>, TransitCallError> {
        self.decrypt_vault_blob(stored_key_id, ciphertext, encryption_context)
    }

    pub async fn encrypt(
        &self,
        encryption_context: &HashMap<String, String>,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, String), TransitCallError> {
        #[derive(serde::Serialize)]
        struct Body<'a> {
            plaintext: &'a str,
            context: &'a str,
        }
        let context = canonical_encryption_context(encryption_context);
        let data = self
            .post_json::<_, SingleCiphertextResponse>(
                &format!("encrypt/{}", self.key_name),
                &Body {
                    plaintext: &STANDARD.encode(plaintext),
                    context: &context,
                },
            )
            .await?;
        Ok((data.ciphertext.into_bytes(), self.stored_key_id()))
    }

    pub async fn decrypt(
        &self,
        stored_key_id: &str,
        ciphertext: &[u8],
        encryption_context: &HashMap<String, String>,
    ) -> Result<Zeroizing<Vec<u8>>, TransitCallError> {
        self.decrypt_vault_blob(stored_key_id, ciphertext, encryption_context)
    }

    async fn decrypt_vault_blob(
        &self,
        stored_key_id: &str,
        ciphertext: &[u8],
        encryption_context: &HashMap<String, String>,
    ) -> Result<Zeroizing<Vec<u8>>, TransitCallError> {
        let parsed = StoredKeyId::parse(stored_key_id).map_err(|error| match error {
            StoredKeyIdError::LegacyAws => TransitCallError::refused(),
            StoredKeyIdError::NotOpenBao | StoredKeyIdError::Malformed => {
                TransitCallError::refused()
            }
        })?;
        if !parsed.matches_config(&self.config.mount, &self.key_name) {
            return Err(TransitCallError::refused());
        }
        let vault_ciphertext = std::str::from_utf8(ciphertext)
            .map_err(|_| TransitCallError::refused())?
            .to_owned();
        #[derive(serde::Serialize)]
        struct Body<'a> {
            ciphertext: &'a str,
            context: &'a str,
        }
        let context = canonical_encryption_context(encryption_context);
        let data = self
            .post_json::<_, SinglePlaintextResponse>(
                &format!("decrypt/{}", self.key_name),
                &Body {
                    ciphertext: &vault_ciphertext,
                    context: &context,
                },
            )
            .await?;
        let plaintext = STANDARD
            .decode(data.plaintext.trim())
            .map_err(|_| TransitCallError::refused())?;
        Ok(Zeroizing::new(plaintext))
    }
}

impl TransitCallError {
    pub fn is_retryable(&self) -> bool {
        self.kind == TransitFailureKind::Unavailable
    }
}