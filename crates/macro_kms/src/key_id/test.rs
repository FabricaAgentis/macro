use super::*;

#[test]
fn stored_key_id_round_trips() {
    let id = StoredKeyId::new("transit", "macro-microsoft-token");
    assert_eq!(id.to_string(), "openbao:transit/macro-microsoft-token");
    assert_eq!(StoredKeyId::parse(&id.to_string()).unwrap(), id);
}

#[test]
fn legacy_aws_arn_is_permanent() {
    assert_eq!(
        StoredKeyId::parse("arn:aws:kms:us-east-1:111122223333:key/abcd"),
        Err(StoredKeyIdError::LegacyAws)
    );
}