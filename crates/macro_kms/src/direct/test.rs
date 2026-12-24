use std::collections::HashMap;

use crate::config::OpenBaoTransitConfig;
use crate::direct::OpenBaoKmsCiphertexts;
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
fn debug_output_redacts_encrypt_capable_flag_only() {
    std::env::set_var("OPENBAO_ADDRESS", "http://127.0.0.1:8200");
    std::env::set_var("OPENBAO_TRANSIT_TOKEN", "secret-token");
    let config = OpenBaoTransitConfig::from_env().unwrap();
    let client = TransitClient::new(config, "macro-cursor-api-key".into());
    let kms = OpenBaoKmsCiphertexts::encrypting(client);
    let printed = format!("{kms:?}");
    assert!(!printed.contains("secret-token"));
    std::env::remove_var("OPENBAO_ADDRESS");
    std::env::remove_var("OPENBAO_TRANSIT_TOKEN");
}