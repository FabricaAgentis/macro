use model::document::FileType;

use super::{content_key, relayed_file_type};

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

const DOCUMENT: &str = "macro|a@example.com/01a273ca-5e11-74fd-b63d-8fa5b3c5cb50";

#[test]
fn a_pdf_is_relayed_from_its_stored_content() {
    let key = content_key(&format!("{DOCUMENT}/1")).expect("content key");

    assert_eq!(
        relayed_file_type(&key, Some(FileType::Pdf)),
        Some(FileType::Pdf)
    );
}

#[test]
fn a_word_file_is_relayed_from_its_converted_pdf_only() {
    let converted = content_key(&format!("{DOCUMENT}/converted.pdf")).expect("converted key");
    let stored = content_key(&format!("{DOCUMENT}/1")).expect("content key");

    assert_eq!(
        relayed_file_type(&converted, Some(FileType::Docx)),
        Some(FileType::Docx)
    );
    assert_eq!(relayed_file_type(&stored, Some(FileType::Docx)), None);
}

#[test]
fn a_file_without_a_type_is_not_relayed() {
    let key = content_key(&format!("{DOCUMENT}/1")).expect("content key");

    assert_eq!(relayed_file_type(&key, None), None);
}
