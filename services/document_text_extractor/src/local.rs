//! Fork addition: read the extraction queue on a local stack.
//!
//! Deployments on AWS run this service as a Lambda fed by the queue. A local
//! stack has no Lambda, so the same handler runs here, one message at a time,
//! polled from the queue the stack already holds. The message carries the
//! `key` and `bucket` attributes the producers write.

use std::{rc::Rc, sync::Arc, time::Duration};

use aws_sdk_sqs::types::{Message, MessageSystemAttributeName};
use lambda_runtime::tracing;
use pdfium_render::prelude::Pdfium;

use crate::{handler::extract_text_citations, service};

/// A message that failed this often is dropped, since nothing else would.
const MAX_RECEIVES: u32 = 5;

/// The `key` and `bucket` attributes of a message, when both are present.
pub fn key_and_bucket(message: &Message) -> Option<(String, String)> {
    let attribute = |name: &str| {
        message
            .message_attributes()?
            .get(name)?
            .string_value()
            .map(str::to_string)
    };
    Some((attribute("key")?, attribute("bucket")?))
}

fn receive_count(message: &Message) -> u32 {
    message
        .attributes()
        .and_then(|attributes| attributes.get(&MessageSystemAttributeName::ApproximateReceiveCount))
        .and_then(|count| count.parse().ok())
        .unwrap_or(1)
}

/// Polls the queue forever and extracts the text of each named document.
pub async fn run_local_queue(
    db: Arc<service::db::DB>,
    s3_client: Arc<service::s3::S3>,
    pdfium: Rc<Pdfium>,
    queue_url: String,
) -> Result<(), lambda_runtime::Error> {
    let sqs_client = aws_sdk_sqs::Client::new(&macro_aws_config::get_macro_aws_config().await);

    loop {
        let response = match sqs_client
            .receive_message()
            .queue_url(&queue_url)
            .wait_time_seconds(20)
            .max_number_of_messages(1)
            .message_attribute_names("All")
            .message_system_attribute_names(MessageSystemAttributeName::ApproximateReceiveCount)
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                tracing::warn!(error=?error, %queue_url, "failed to poll the text extraction queue");
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            }
        };

        for message in response.messages.unwrap_or_default() {
            let Some((key, bucket)) = key_and_bucket(&message) else {
                tracing::warn!(?message, "discarding extraction message without key and bucket");
                delete(&sqs_client, &queue_url, &message).await;
                continue;
            };

            match extract_text_citations::extract_text_from_document(
                &key,
                &bucket,
                pdfium.clone(),
                s3_client.clone(),
                db.clone(),
            )
            .await
            {
                Ok(_) => delete(&sqs_client, &queue_url, &message).await,
                Err(error) if receive_count(&message) >= MAX_RECEIVES => {
                    tracing::error!(error=?error, %key, "giving up on extraction message");
                    delete(&sqs_client, &queue_url, &message).await;
                }
                Err(error) => {
                    tracing::warn!(error=?error, %key, "extraction failed, it will be tried again");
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
        tracing::warn!(error=?error, "failed to delete extraction message");
    }
}

#[cfg(test)]
mod test;
