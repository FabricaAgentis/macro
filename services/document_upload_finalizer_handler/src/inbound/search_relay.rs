//! Fork addition: tell search, and the text extractor, about an uploaded PDF
//! and about the PDF a Word file was converted to.
//!
//! Deployments on AWS do this with the `search_upload_handler` Lambda, fed by
//! EventBridge. A local stack has only the S3 notification this worker already
//! reads, so the same relay runs here, after finalization.

use anyhow::Context as _;
use document_storage_service_client::DocumentStorageServiceClient;
use lambda_runtime::tracing;
use macro_env_var::maybe_env_vars;
use macro_service_urls::DocumentStorageServiceUrl;
use model::document::FileType;
use s3_key::DocumentKey;

#[cfg(test)]
mod test;

maybe_env_vars! {
    struct DocumentStorageServiceAuthKey;
    struct DocumentTextExtractorQueueUrl;
}

/// Relays uploaded PDF files to search indexing.
pub struct SearchRelay {
    dss_client: DocumentStorageServiceClient,
    extraction: Option<ExtractionQueue>,
}

/// The queue the text extractor reads, so a PDF is read once, when it arrives.
struct ExtractionQueue {
    sqs_client: aws_sdk_sqs::Client,
    queue_url: String,
}

impl SearchRelay {
    /// Builds the relay from the environment, or `None` when the stack has no
    /// document storage service credentials.
    pub async fn from_env() -> Result<Option<Self>, anyhow::Error> {
        let Some(auth_key) = DocumentStorageServiceAuthKey::new() else {
            tracing::warn!("no document storage service key; uploads are not sent to search");
            return Ok(None);
        };
        let url = DocumentStorageServiceUrl::new()?.to_string();

        let extraction = match DocumentTextExtractorQueueUrl::new() {
            Some(queue_url) => Some(ExtractionQueue {
                sqs_client: aws_sdk_sqs::Client::new(
                    &macro_aws_config::get_macro_aws_config().await,
                ),
                queue_url: queue_url.to_string(),
            }),
            None => None,
        };

        Ok(Some(Self {
            dss_client: DocumentStorageServiceClient::new(auth_key.to_string(), url),
            extraction,
        }))
    }

    /// Publishes a content upload for the object, when it is a PDF document or
    /// the PDF a Word document was converted to, and asks for its text.
    pub async fn relay(&self, bucket: &str, key: &str) -> Result<(), anyhow::Error> {
        let Some(document_key) = content_key(key) else {
            return Ok(());
        };
        let Some(document_id) = document_key.document_id() else {
            return Ok(());
        };

        let Some(document) = self
            .dss_client
            .get_document_basic(document_id)
            .await
            .context("failed to fetch document basic info")?
        else {
            tracing::warn!(document_id, "uploaded object has no document");
            return Ok(());
        };

        let Some(file_type) = relayed_file_type(&document_key, document.try_file_type()) else {
            return Ok(());
        };

        self.dss_client
            .publish_document_content_uploaded(
                document_id,
                file_type,
                document_key.version_id_string(),
            )
            .await?;

        tracing::info!(document_id, "relayed document content upload");

        if let Some(extraction) = &self.extraction {
            extraction.enqueue(bucket, key, document_id).await?;
        }

        Ok(())
    }
}

impl ExtractionQueue {
    /// Asks the text extractor to read the object, with the attributes it expects.
    async fn enqueue(&self, bucket: &str, key: &str, document_id: &str) -> Result<(), anyhow::Error> {
        let attribute = |value: &str| {
            aws_sdk_sqs::types::MessageAttributeValue::builder()
                .data_type("String")
                .string_value(value)
                .build()
        };
        self.sqs_client
            .send_message()
            .queue_url(&self.queue_url)
            .message_body(document_id)
            .message_attributes("key", attribute(key)?)
            .message_attributes("bucket", attribute(bucket)?)
            .send()
            .await
            .context("failed to ask for text extraction")?;

        Ok(())
    }
}

/// The file type to relay for a document key, or `None` when search has
/// nothing to read there: a PDF is read from its stored content, and a Word
/// file from the PDF it was converted to, never from the Word bytes.
fn relayed_file_type(document_key: &DocumentKey, file_type: Option<FileType>) -> Option<FileType> {
    match file_type? {
        FileType::Pdf if !document_key.is_converted_pdf() => Some(FileType::Pdf),
        FileType::Docx if document_key.is_converted_pdf() => Some(FileType::Docx),
        _ => None,
    }
}

/// The key when it holds the content of a document.
fn content_key(key: &str) -> Option<DocumentKey> {
    let document_key = DocumentKey::from_s3_key(key).ok()?;

    if document_key.is_temp()
        || document_key.is_bom_part()
        || document_key.is_sync_service_snapshot()
        || document_key.is_upgraded_office()
    {
        return None;
    }

    Some(document_key)
}
