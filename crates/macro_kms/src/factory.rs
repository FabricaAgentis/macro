use std::sync::Arc;

use aws_sdk_kms::Client;

use crate::config::{resolve_transit_key_name, OpenBaoTransitConfig};
use crate::direct::OpenBaoKmsCiphertexts;
use crate::envelope::OpenBaoEnvelopeKms;
use crate::provider::{macro_kms_provider_from_env, ConfigError, MacroKmsProvider};
use crate::transit::TransitClient;

/// Default OpenBao Transit key names for each encryption domain.
pub mod keys {
    pub const MICROSOFT_TOKEN: &str = "macro-microsoft-token";
    pub const CODEX_OAUTH: &str = "macro-codex-oauth";
    pub const MCP_OAUTH: &str = "macro-mcp-oauth";
    pub const CURSOR_API_KEY: &str = "macro-cursor-api-key";
    pub const WHATSAPP_SESSION: &str = "macro-whatsapp-session";
}

pub(crate) fn transit_client(
    transit_env: &'static str,
    default_key: &'static str,
) -> Result<TransitClient, ConfigError> {
    let _ = macro_kms_provider_from_env()?;
    let config = OpenBaoTransitConfig::from_env()?;
    let key = resolve_transit_key_name(transit_env, default_key)?;
    Ok(TransitClient::new(config, key.0))
}

/// Direct KMS encrypt/decrypt backend for one domain.
#[derive(Clone)]
pub enum DirectKmsEncrypting {
    Aws(cursor_api_key::cipher::AwsKmsCiphertexts),
    OpenBao(OpenBaoKmsCiphertexts),
}

#[async_trait::async_trait]
impl cursor_api_key::cipher::KmsCiphertexts for DirectKmsEncrypting {
    async fn encrypt(
        &self,
        encryption_context: std::collections::HashMap<String, String>,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, String), cursor_api_key::cipher::KmsCiphertextsError> {
        match self {
            Self::Aws(inner) => inner.encrypt(encryption_context, plaintext).await,
            Self::OpenBao(inner) => inner.encrypt(encryption_context, plaintext).await,
        }
    }

    async fn decrypt(
        &self,
        kms_key_id: &str,
        ciphertext: &[u8],
        encryption_context: std::collections::HashMap<String, String>,
    ) -> Result<zeroize::Zeroizing<Vec<u8>>, cursor_api_key::cipher::KmsCiphertextsError> {
        match self {
            Self::Aws(inner) => {
                inner
                    .decrypt(kms_key_id, ciphertext, encryption_context)
                    .await
            }
            Self::OpenBao(inner) => {
                inner
                    .decrypt(kms_key_id, ciphertext, encryption_context)
                    .await
            }
        }
    }
}

/// Decrypt-only direct KMS backend (agent harness readers).
#[derive(Clone)]
pub enum DirectKmsDecrypting {
    Aws(cursor_api_key::cipher::AwsKmsCiphertexts),
    OpenBao(OpenBaoKmsCiphertexts),
}

#[async_trait::async_trait]
impl cursor_api_key::cipher::KmsCiphertexts for DirectKmsDecrypting {
    async fn encrypt(
        &self,
        _encryption_context: std::collections::HashMap<String, String>,
        _plaintext: &[u8],
    ) -> Result<(Vec<u8>, String), cursor_api_key::cipher::KmsCiphertextsError> {
        Err(cursor_api_key::cipher::KmsCiphertextsError)
    }

    async fn decrypt(
        &self,
        kms_key_id: &str,
        ciphertext: &[u8],
        encryption_context: std::collections::HashMap<String, String>,
    ) -> Result<zeroize::Zeroizing<Vec<u8>>, cursor_api_key::cipher::KmsCiphertextsError> {
        match self {
            Self::Aws(inner) => {
                inner
                    .decrypt(kms_key_id, ciphertext, encryption_context)
                    .await
            }
            Self::OpenBao(inner) => {
                inner
                    .decrypt(kms_key_id, ciphertext, encryption_context)
                    .await
            }
        }
    }
}

pub fn direct_kms_encrypting(
    aws: &Client,
    aws_key_id: String,
    transit_env: &'static str,
    default_transit_key: &'static str,
) -> Result<DirectKmsEncrypting, ConfigError> {
    match macro_kms_provider_from_env()? {
        MacroKmsProvider::Aws => Ok(DirectKmsEncrypting::Aws(
            cursor_api_key::cipher::AwsKmsCiphertexts::new(aws.clone(), aws_key_id),
        )),
        MacroKmsProvider::OpenBao => {
            let client = transit_client(transit_env, default_transit_key)?;
            Ok(DirectKmsEncrypting::OpenBao(OpenBaoKmsCiphertexts::encrypting(
                client,
            )))
        }
    }
}

pub fn direct_kms_decrypting(
    aws: &Client,
    transit_env: &'static str,
    default_transit_key: &'static str,
) -> Result<DirectKmsDecrypting, ConfigError> {
    match macro_kms_provider_from_env()? {
        MacroKmsProvider::Aws => Ok(DirectKmsDecrypting::Aws(
            cursor_api_key::cipher::AwsKmsCiphertexts::decrypting(aws.clone()),
        )),
        MacroKmsProvider::OpenBao => {
            let client = transit_client(transit_env, default_transit_key)?;
            Ok(DirectKmsDecrypting::OpenBao(OpenBaoKmsCiphertexts::decrypting(
                client,
            )))
        }
    }
}

/// Builds a domain-specific decrypt-only Transit client when OpenBao is active.
pub fn openbao_direct_decrypting_for(
    transit_env: &'static str,
    default_transit_key: &'static str,
) -> Result<OpenBaoKmsCiphertexts, ConfigError> {
    let client = transit_client(transit_env, default_transit_key)?;
    Ok(OpenBaoKmsCiphertexts::decrypting(client))
}

pub fn openbao_envelope(
    transit_env: &'static str,
    default_transit_key: &'static str,
) -> Result<OpenBaoEnvelopeKms, ConfigError> {
    let client = transit_client(transit_env, default_transit_key)?;
    Ok(OpenBaoEnvelopeKms::new(client))
}

/// Shared envelope data-key handle used by multiple call sites.
#[derive(Clone)]
pub enum EnvelopeDataKeys {
    OpenBao(OpenBaoEnvelopeKms),
}

pub fn envelope_data_keys(
    aws: &Client,
    aws_key_id: String,
    transit_env: &'static str,
    default_transit_key: &'static str,
) -> Result<EnvelopeBackend, ConfigError> {
    match macro_kms_provider_from_env()? {
        MacroKmsProvider::Aws => Ok(EnvelopeBackend::Aws {
            client: aws.clone(),
            key_id: aws_key_id,
        }),
        MacroKmsProvider::OpenBao => Ok(EnvelopeBackend::OpenBao(openbao_envelope(
            transit_env,
            default_transit_key,
        )?)),
    }
}

#[derive(Clone)]
pub enum EnvelopeBackend {
    Aws {
        client: Client,
        key_id: String,
    },
    OpenBao(OpenBaoEnvelopeKms),
}

/// Microsoft-token-sized provider seam for `authentication_service`.
#[derive(Clone)]
pub enum MicrosoftDataKeyProvider {
    Aws {
        client: Client,
        key_id: String,
    },
    OpenBao(OpenBaoEnvelopeKms),
}

pub fn microsoft_data_key_provider(
    aws: &Client,
    configured_aws_key_id: &str,
) -> Result<MicrosoftDataKeyProvider, ConfigError> {
    match macro_kms_provider_from_env()? {
        MacroKmsProvider::Aws => {
            if configured_aws_key_id.trim().is_empty() {
                return Err(ConfigError::Blank("MICROSOFT_TOKEN_KMS_KEY_ID"));
            }
            Ok(MicrosoftDataKeyProvider::Aws {
                client: aws.clone(),
                key_id: configured_aws_key_id.to_owned(),
            })
        }
        MacroKmsProvider::OpenBao => Ok(MicrosoftDataKeyProvider::OpenBao(openbao_envelope(
            "MICROSOFT_TOKEN_TRANSIT_KEY",
            keys::MICROSOFT_TOKEN,
        )?)),
    }
}

/// WhatsApp session KMS backends.
#[derive(Clone)]
pub enum WhatsappKmsBackend {
    Aws {
        client: Client,
        key_id: String,
    },
    OpenBao(OpenBaoEnvelopeKms),
}

pub fn whatsapp_kms(
    aws: &Client,
    aws_key_id: String,
) -> Result<WhatsappKmsBackend, ConfigError> {
    match macro_kms_provider_from_env()? {
        MacroKmsProvider::Aws => Ok(WhatsappKmsBackend::Aws {
            client: aws.clone(),
            key_id: aws_key_id,
        }),
        MacroKmsProvider::OpenBao => Ok(WhatsappKmsBackend::OpenBao(openbao_envelope(
            "WHATSAPP_SESSION_TRANSIT_KEY",
            keys::WHATSAPP_SESSION,
        )?)),
    }
}

#[cfg(test)]
mod test {
    use aws_sdk_kms::Client;

    use super::*;
    use crate::test_env::{remove_var, set_var, EnvGuard};

    fn aws_client() -> Client {
        Client::from_conf(aws_sdk_kms::Config::builder().behavior_version_latest().build())
    }

    fn openbao_test_env() {
        set_var("MACRO_KMS_PROVIDER", "openbao");
        set_var("OPENBAO_ADDRESS", "http://127.0.0.1:8200");
        set_var("OPENBAO_TRANSIT_TOKEN", "test-token");
        remove_var("OPENBAO_TRANSIT_TOKEN_FILE");
        remove_var("WHATSAPP_SESSION_TRANSIT_KEY");
    }

    fn clear_openbao_test_env() {
        remove_var("MACRO_KMS_PROVIDER");
        remove_var("OPENBAO_ADDRESS");
        remove_var("OPENBAO_TRANSIT_TOKEN");
        remove_var("WHATSAPP_SESSION_TRANSIT_KEY");
    }

    #[test]
    fn whatsapp_kms_ignores_legacy_aws_alias_when_openbao_is_active() {
        let _guard = EnvGuard::new();
        openbao_test_env();
        let result = whatsapp_kms(
            &aws_client(),
            "alias/whatsapp-session-service-local".to_owned(),
        );
        assert!(matches!(result, Ok(WhatsappKmsBackend::OpenBao(_))));
        clear_openbao_test_env();
    }

    #[test]
    fn whatsapp_kms_rejects_invalid_transit_key_override() {
        let _guard = EnvGuard::new();
        openbao_test_env();
        set_var("WHATSAPP_SESSION_TRANSIT_KEY", "alias/bad");
        let result = whatsapp_kms(
            &aws_client(),
            "alias/whatsapp-session-service-local".to_owned(),
        );
        assert!(matches!(result, Err(ConfigError::InvalidKeyName(_))));
        clear_openbao_test_env();
    }
}

pub fn direct_kms_encrypting_arc(
    aws: &Client,
    aws_key_id: String,
    transit_env: &'static str,
    default_transit_key: &'static str,
) -> Result<Arc<dyn cursor_api_key::cipher::KmsCiphertexts + Send + Sync>, ConfigError> {
    Ok(Arc::new(direct_kms_encrypting(
        aws,
        aws_key_id,
        transit_env,
        default_transit_key,
    )?))
}