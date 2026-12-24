use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use cursor_api_key::cipher::KmsCiphertexts;
use zeroize::Zeroizing;

use crate::key_id::{StoredKeyId, StoredKeyIdError};
use crate::transit::{TransitCallError, TransitClient};

/// Direct Transit encrypt/decrypt implementing [`KmsCiphertexts`].
#[derive(Clone)]
pub struct OpenBaoKmsCiphertexts {
    client: Arc<TransitClient>,
    encrypt_capable: bool,
}

impl std::fmt::Debug for OpenBaoKmsCiphertexts {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("OpenBaoKmsCiphertexts")
            .field("stored_key_id", &self.client.stored_key_id())
            .field("encrypt_capable", &self.encrypt_capable)
            .finish()
    }
}

impl OpenBaoKmsCiphertexts {
    pub fn encrypting(client: TransitClient) -> Self {
        Self {
            client: Arc::new(client),
            encrypt_capable: true,
        }
    }

    pub fn decrypting(client: TransitClient) -> Self {
        Self {
            client: Arc::new(client),
            encrypt_capable: false,
        }
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum DirectKmsError {
    #[error("kms ciphertext operation was refused")]
    Refused,
    #[error("kms ciphertext operation is temporarily unavailable")]
    Unavailable,
    #[error("stored kms key requires reconnect")]
    LegacyProviderMismatch,
}

impl DirectKmsError {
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

impl OpenBaoKmsCiphertexts {
    async fn decrypt_inner(
        &self,
        kms_key_id: &str,
        ciphertext: &[u8],
        encryption_context: HashMap<String, String>,
    ) -> Result<Zeroizing<Vec<u8>>, DirectKmsError> {
        match StoredKeyId::parse(kms_key_id) {
            Ok(_) => {}
            Err(StoredKeyIdError::LegacyAws) => {
                return Err(DirectKmsError::LegacyProviderMismatch);
            }
            Err(StoredKeyIdError::NotOpenBao | StoredKeyIdError::Malformed) => {
                return Err(DirectKmsError::Refused);
            }
        }
        self.client
            .decrypt(kms_key_id, ciphertext, &encryption_context)
            .await
            .map_err(DirectKmsError::from_transit)
    }
}

#[cfg(test)]
#[path = "direct/test.rs"]
mod test;

#[async_trait]
impl KmsCiphertexts for OpenBaoKmsCiphertexts {
    async fn encrypt(
        &self,
        encryption_context: HashMap<String, String>,
        plaintext: &[u8],
    ) -> Result<(Vec<u8>, String), cursor_api_key::cipher::KmsCiphertextsError> {
        if !self.encrypt_capable {
            return Err(cursor_api_key::cipher::KmsCiphertextsError);
        }
        self.client
            .encrypt(&encryption_context, plaintext)
            .await
            .map_err(|_| cursor_api_key::cipher::KmsCiphertextsError)
    }

    async fn decrypt(
        &self,
        kms_key_id: &str,
        ciphertext: &[u8],
        encryption_context: HashMap<String, String>,
    ) -> Result<Zeroizing<Vec<u8>>, cursor_api_key::cipher::KmsCiphertextsError> {
        self.decrypt_inner(kms_key_id, ciphertext, encryption_context)
            .await
            .map_err(|_| cursor_api_key::cipher::KmsCiphertextsError)
    }
}