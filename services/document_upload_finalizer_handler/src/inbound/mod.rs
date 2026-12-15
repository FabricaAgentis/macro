//! Inbound transport adapters for upload finalization events.

pub mod eventbridge;
pub mod local_sqs;
pub mod s3_event_poller;
pub mod s3_notification;
pub mod search_relay;
