use super::content_key;

#[test]
fn a_versioned_upload_is_content() {
    let key = content_key("macro|a@example.com/01a273ca-5e11-74fd-b63d-8fa5b3c5cb50/7")
        .expect("content key");

    assert_eq!(
        key.document_id(),
        Some("01a273ca-5e11-74fd-b63d-8fa5b3c5cb50")
    );
    assert_eq!(key.version_id_string().as_deref(), Some("7"));
}

#[test]
fn an_unparseable_key_is_not_content() {
    assert!(content_key("nothing").is_none());
}
