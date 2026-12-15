use aws_sdk_sqs::types::{Message, MessageAttributeValue};

use super::key_and_bucket;

fn attribute(value: &str) -> MessageAttributeValue {
    MessageAttributeValue::builder()
        .data_type("String")
        .string_value(value)
        .build()
        .expect("attribute")
}

#[test]
fn a_message_with_key_and_bucket_is_read() {
    let message = Message::builder()
        .message_attributes("key", attribute("macro|a@example.com/doc/1"))
        .message_attributes("bucket", attribute("doc-storage"))
        .build();

    assert_eq!(
        key_and_bucket(&message),
        Some((
            "macro|a@example.com/doc/1".to_string(),
            "doc-storage".to_string()
        ))
    );
}

#[test]
fn a_message_without_a_bucket_is_not_read() {
    let message = Message::builder()
        .message_attributes("key", attribute("k"))
        .build();

    assert_eq!(key_and_bucket(&message), None);
}
