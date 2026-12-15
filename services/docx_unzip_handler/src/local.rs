//! Fork addition: read the upload queue on a local stack.
//!
//! Deployments on AWS run this service as a Lambda fed by S3 notifications on
//! the Word upload bucket. A local stack has no Lambda, so the same handler
//! runs here, for each notification polled from the queue the bucket feeds.

use std::time::Duration;

use aws_lambda_events::event::s3::S3Event;
use aws_sdk_sqs::types::{Message, MessageSystemAttributeName};
use lambda_runtime::{Context as LambdaContext, LambdaEvent, tracing};
use macro_env_var::maybe_env_vars;

use crate::{context::Context, handler::handler};

/// A message that failed this often is dropped, since nothing else would.
const MAX_RECEIVES: u32 = 5;

maybe_env_vars! {
    struct LocalDocxQueueUrl;
}

/// The queue to poll, when this stack runs the service without a Lambda.
pub fn queue_url() -> Option<String> {
    LocalDocxQueueUrl::new().map(|url| url.to_string())
}

/// The S3 notification a message carries, or `None` when it is no such event.
pub fn s3_event_from_body(body: &str) -> Option<S3Event> {
    serde_json::from_str::<S3Event>(body)
        .ok()
        .filter(|event| !event.records.is_empty())
}

fn receive_count(message: &Message) -> u32 {
    message
        .attributes()
        .and_then(|attributes| attributes.get(&MessageSystemAttributeName::ApproximateReceiveCount))
        .and_then(|count| count.parse().ok())
        .unwrap_or(1)
}

/// Polls the queue forever and unzips each uploaded Word file.
pub async fn run_local_queue(context: Context, queue_url: String) -> Result<(), lambda_runtime::Error> {
    let sqs_client = aws_sdk_sqs::Client::new(&macro_aws_config::get_macro_aws_config().await);

    loop {
        let response = match sqs_client
            .receive_message()
            .queue_url(&queue_url)
            .wait_time_seconds(20)
            .max_number_of_messages(1)
            .message_system_attribute_names(MessageSystemAttributeName::ApproximateReceiveCount)
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                tracing::warn!(error=?error, %queue_url, "failed to poll the Word upload queue");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };

        for message in response.messages.unwrap_or_default() {
            let Some(event) = message.body().and_then(s3_event_from_body) else {
                tracing::warn!(?message, "discarding a message that is no S3 notification");
                delete(&sqs_client, &queue_url, &message).await;
                continue;
            };

            match handler(context.clone(), LambdaEvent::new(event, LambdaContext::default())).await {
                Ok(()) => delete(&sqs_client, &queue_url, &message).await,
                Err(error) if receive_count(&message) >= MAX_RECEIVES => {
                    tracing::error!(error=?error, "giving up on a Word upload message");
                    delete(&sqs_client, &queue_url, &message).await;
                }
                Err(error) => {
                    tracing::warn!(error=?error, "unzip failed, it will be tried again");
                }
            }
        }
    }
}

async fn delete(sqs_client: &aws_sdk_sqs::Client, queue_url: &str, message: &Message) {
    let Some(receipt_handle) = message.receipt_handle() else {
        return;
    };
    if let Err(error) = sqs_client
        .delete_message()
        .queue_url(queue_url)
        .receipt_handle(receipt_handle)
        .send()
        .await
    {
        tracing::warn!(error=?error, "failed to delete a Word upload message");
    }
}

#[cfg(test)]
mod test;
