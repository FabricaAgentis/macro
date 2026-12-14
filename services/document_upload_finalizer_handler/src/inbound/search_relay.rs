//! Fork addition: tell search about an uploaded PDF.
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
}

/// Relays uploaded PDF files to search indexing.
pub struct SearchRelay {
    dss_client: DocumentStorageServiceClient,
}

impl SearchRelay {
    /// Builds the relay from the environment, or `None` when the stack has no
    /// document storage service credentials.
    pub fn from_env() -> Result<Option<Self>, anyhow::Error> {
        let Some(auth_key) = DocumentStorageServiceAuthKey::new() else {
            tracing::warn!("no document storage service key; uploads are not sent to search");
            return Ok(None);
        };
        let url = DocumentStorageServiceUrl::new()?.to_string();

        Ok(Some(Self {
            dss_client: DocumentStorageServiceClient::new(auth_key.to_string(), url),
        }))
    }

    /// Publishes a content upload for the object, when it is a PDF document.
    pub async fn relay(&self, key: &str) -> Result<(), anyhow::Error> {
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

        if !matches!(document.try_file_type(), Some(FileType::Pdf)) {
            return Ok(());
        }

        self.dss_client
            .publish_document_content_uploaded(
                document_id,
                FileType::Pdf,
                document_key.version_id_string(),
            )
            .await?;

        tracing::info!(document_id, "relayed document content upload");

        Ok(())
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
