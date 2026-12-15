use super::s3_event_from_body;

const NOTIFICATION: &str = r#"{"Records":[{"eventVersion":"2.1","eventSource":"aws:s3","awsRegion":"us-east-1","eventTime":"2026-12-15T10:00:00.000Z","eventName":"ObjectCreated:Put","userIdentity":{"principalId":"x"},"requestParameters":{"sourceIPAddress":"127.0.0.1"},"responseElements":{"x-amz-request-id":"1","x-amz-id-2":"2"},"s3":{"s3SchemaVersion":"1.0","configurationId":"docx","bucket":{"name":"docx-upload","ownerIdentity":{"principalId":"x"},"arn":"arn:aws:s3:::docx-upload"},"object":{"key":"macro%7Ca%40example.com/doc/bom","size":10,"eTag":"e","sequencer":"1"}}}]}"#;

#[test]
fn an_s3_notification_is_read() {
    let event = s3_event_from_body(NOTIFICATION).expect("event");

    assert_eq!(event.records.len(), 1);
    assert_eq!(
        event.records[0].s3.bucket.name.as_deref(),
        Some("docx-upload")
    );
}

#[test]
fn a_test_event_without_records_is_not_read() {
    assert!(s3_event_from_body(r#"{"Event":"s3:TestEvent"}"#).is_none());
    assert!(s3_event_from_body("not json").is_none());
}
