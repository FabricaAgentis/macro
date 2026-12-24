use crate::config::OpenBaoTransitConfig;
use crate::direct::{DirectKmsError, OpenBaoKmsCiphertexts};
use crate::key_id::StoredKeyIdError;
use crate::key_id::StoredKeyId;
use crate::transit::TransitClient;

#[tokio::test]
async fn legacy_arn_maps_to_permanent_class() {
    assert_eq!(
        StoredKeyId::parse("arn:aws:kms:us-east-1:111122223333:key/x"),
        Err(StoredKeyIdError::LegacyAws)
    );
}

#[test]
fn direct_kms_error_retryable_only_when_unavailable() {
    assert!(DirectKmsError::Unavailable.is_retryable());
    assert!(!DirectKmsError::Refused.is_retryable());
    assert!(!DirectKmsError::LegacyProviderMismatch.is_retryable());
}

#[test]
fn debug_output_redacts_encrypt_capable_flag_only() {
    let config = OpenBaoTransitConfig::for_test(
        "http://127.0.0.1:8200",
        "transit",
        "secret-token",
    );
    let client = TransitClient::new(config, "macro-cursor-api-key".into());
    let kms = OpenBaoKmsCiphertexts::encrypting(client);
    let printed = format!("{kms:?}");
    assert!(!printed.contains("secret-token"));
}