//! OpenBao Transit and AWS KMS helpers shared by Macro encryption call sites.
//!
//! Raw Transit HTTP lives here (not in `openbao_client`, which is Passwords KV).

#![cfg_attr(not(test), forbid(unsafe_code))]

pub mod config;
pub mod provider;
mod context;
mod direct;
mod envelope;
mod factory;
mod key_id;
mod transit;
#[cfg(test)]
mod test_env;

pub use config::{OpenBaoTransitConfig, TransitKeyName};
pub use context::canonical_encryption_context;
pub use direct::OpenBaoKmsCiphertexts;
pub use envelope::OpenBaoEnvelopeKms;
pub use factory::{
    direct_kms_decrypting, direct_kms_encrypting, direct_kms_encrypting_arc, envelope_data_keys,
    keys, microsoft_data_key_provider, openbao_direct_decrypting_for, openbao_envelope,
    whatsapp_kms,
    DirectKmsDecrypting, DirectKmsEncrypting, EnvelopeBackend, MicrosoftDataKeyProvider,
    WhatsappKmsBackend,
};
pub use envelope::EnvelopeKmsError;
pub use key_id::StoredKeyId;
pub use provider::{ConfigError, MacroKmsProvider, macro_kms_provider_from_env};
pub use transit::{TransitCallError, TransitClient};