use std::collections::HashMap;
use std::sync::Arc;

use zeroize::Zeroizing;

use crate::key_id::{StoredKeyId, StoredKeyIdError};
use crate::transit::{TransitCallError, TransitClient};

/// Envelope encryption data-key operations backed by OpenBao Transit.
#[derive(Clone)]
pub struct OpenBaoEnvelopeKms {
    client: Arc<TransitClient>,
}

impl std::fmt::Debug for OpenBaoEnvelopeKms {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenBaoEnvelopeKms")
            .field("stored_key_id", &self.client.stored_key_id())
            .finish()
    }
}

impl OpenBaoEnvelopeKms {
    pub fn new(client: TransitClient) -> Self {
        Self {
            client: Arc::new(client),
        }
    }

    pub async fn generate_data_key(
        &self,
        encryption_context: HashMap<String, String>,
    ) -> Result<EnvelopeDataKey, EnvelopeKmsError> {
        let generated = self
            .client
            .generate_data_key(&encryption_context)
            .await
            .map_err(EnvelopeKmsError::from_transit)?;
        Ok(EnvelopeDataKey {
            plaintext: generated.plaintext,
            encrypted: generated.ciphertext,
            kms_key_id: generated.stored_key_id,
        })
    }

    pub async fn decrypt_data_key(
        &self,
        kms_key_id: &str,
        encrypted_data_key: &[u8],
        encryption_context: HashMap<String, String>,
    ) -> Result<Zeroizing<Vec<u8>>, EnvelopeKmsError> {
        match StoredKeyId::parse(kms_key_id) {
            Ok(_) => {}
            Err(StoredKeyIdError::LegacyAws) => {
                return Err(EnvelopeKmsError::LegacyProviderMismatch);
            }
            Err(StoredKeyIdError::NotOpenBao | StoredKeyIdError::Malformed) => {
                return Err(EnvelopeKmsError::Refused);
            }
        }
        self.client
            .decrypt_data_key(kms_key_id, encrypted_data_key, &encryption_context)
            .await
            .map_err(EnvelopeKmsError::from_transit)
    }
}

pub struct EnvelopeDataKey {
    pub plaintext: Zeroizing<Vec<u8>>,
    pub encrypted: Vec<u8>,
    pub kms_key_id: String,
}

impl std::fmt::Debug for EnvelopeDataKey {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("EnvelopeDataKey")
            .field("kms_key_id", &self.kms_key_id)
            .finish_non_exhaustive()
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum EnvelopeKmsError {
    #[error("kms data-key operation was refused")]
    Refused,
    #[error("kms data-key operation is temporarily unavailable")]
    Unavailable,
    #[error("stored kms key requires reconnect")]
    LegacyProviderMismatch,
}

impl EnvelopeKmsError {
    pub const fn is_retryable(&self) -> bool {
        matches!(self, Self::Unavailable)
    }

    fn from_transit(error: TransitCallError) -> Self {
        if error.is_retryable() {
            Self::Unavailable
        } else {
            Self::Refused
        }
    }
}