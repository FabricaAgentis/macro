use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::header::{
    CACHE_CONTROL, CONTENT_DISPOSITION, CONTENT_LENGTH, CONTENT_SECURITY_POLICY, CONTENT_TYPE,
    ETAG, HeaderName, HeaderValue, X_CONTENT_TYPE_OPTIONS,
};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

use crate::service::s3::client::S3Client;

const CROSS_ORIGIN_RESOURCE_POLICY: HeaderName =
    HeaderName::from_static("cross-origin-resource-policy");
const STATIC_FILE_CSP: &str = "default-src 'none'; style-src 'unsafe-inline'; img-src data:;";

#[derive(serde::Deserialize)]
pub struct Params {
    pub file_id: String,
}

/// Reject empty, dot-segment, path-separator or control-character file ids
/// before constructing an S3 key.
pub fn is_valid_file_id(file_id: &str) -> bool {
    !file_id.is_empty()
        && file_id != "."
        && file_id != ".."
        && !file_id
            .chars()
            .any(|c| c == '/' || c == '\\' || c.is_control() || c.is_whitespace())
}

/// Allowlist of passive media types safe to render inline. Active or unknown
/// types (HTML, SVG, XML, scripts, binary streams) are forced to download via
/// `Content-Disposition: attachment`.
pub fn is_safe_inline_content_type(content_type: &str) -> bool {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(
        essence.as_str(),
        "image/png"
            | "image/jpeg"
            | "image/jpg"
            | "image/webp"
            | "image/gif"
            | "image/avif"
            | "image/bmp"
            | "image/x-icon"
            | "image/vnd.microsoft.icon"
            | "image/heic"
            | "image/heif"
            | "video/mp4"
            | "video/webm"
            | "video/ogg"
            | "video/quicktime"
            | "audio/mpeg"
            | "audio/ogg"
            | "audio/wav"
            | "audio/webm"
            | "audio/mp4"
    )
}

pub fn build_file_headers(
    content_type: Option<&str>,
    content_length: Option<i64>,
    e_tag: Option<&str>,
) -> HeaderMap {
    let mut headers = HeaderMap::new();
    let raw_ct = content_type
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or("application/octet-stream");
    let ct_header = HeaderValue::from_str(raw_ct)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));
    let ct_for_check = ct_header.to_str().unwrap_or("application/octet-stream");
    let safe_inline = is_safe_inline_content_type(ct_for_check);

    headers.insert(CONTENT_TYPE, ct_header);
    if let Some(length) = content_length.filter(|length| *length >= 0)
        && let Ok(value) = HeaderValue::from_str(&length.to_string())
    {
        headers.insert(CONTENT_LENGTH, value);
    }
    if let Some(etag) = e_tag.map(str::trim).filter(|value| !value.is_empty())
        && let Ok(value) = HeaderValue::from_str(etag)
    {
        headers.insert(ETAG, value);
    }
    headers.insert(CACHE_CONTROL, HeaderValue::from_static("private, no-store"));
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static("nosniff"));
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(STATIC_FILE_CSP),
    );
    headers.insert(
        CROSS_ORIGIN_RESOURCE_POLICY,
        HeaderValue::from_static("cross-origin"),
    );
    if !safe_inline {
        headers.insert(CONTENT_DISPOSITION, HeaderValue::from_static("attachment"));
    }
    headers
}

/// Stream static file bytes directly from S3 without requiring DynamoDB
/// metadata. Streaming (rather than a cross-origin 302 to S3) keeps responses
/// same-origin, preserves security headers, and prevents server-side
/// `StaticFileServiceClient` from forwarding `x-internal-auth-key` on redirect.
#[tracing::instrument(skip(storage_client))]
pub async fn handle_get_file(
    State(storage_client): State<Arc<S3Client>>,
    Path(Params { file_id }): Path<Params>,
) -> Result<Response, Response> {
    if !is_valid_file_id(&file_id) {
        return Err((StatusCode::BAD_REQUEST, "invalid file id").into_response());
    }

    let s3_key = s3_key::StaticFileKey::new(&file_id).to_key();
    let object = storage_client
        .get_object(&s3_key)
        .await
        .map_err(|err| {
            tracing::error!(error=?err, "error reading static file from S3");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal server error").into_response()
        })?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "file not found").into_response())?;

    let headers = build_file_headers(
        object.content_type(),
        object.content_length(),
        object.e_tag(),
    );
    let body = Body::new(object.body.into_inner());
    Ok((StatusCode::OK, headers, body).into_response())
}

/// Answer HEAD for a static file using S3 HeadObject so no object bytes are
/// transferred.
#[tracing::instrument(skip(storage_client))]
pub async fn handle_head_file(
    State(storage_client): State<Arc<S3Client>>,
    Path(Params { file_id }): Path<Params>,
) -> Result<Response, Response> {
    if !is_valid_file_id(&file_id) {
        return Err((StatusCode::BAD_REQUEST, "invalid file id").into_response());
    }

    let s3_key = s3_key::StaticFileKey::new(&file_id).to_key();
    let object = storage_client
        .head_object(&s3_key)
        .await
        .map_err(|err| {
            tracing::error!(error=?err, "error checking static file in S3");
            (StatusCode::INTERNAL_SERVER_ERROR, "internal server error").into_response()
        })?
        .ok_or_else(|| (StatusCode::NOT_FOUND, "file not found").into_response())?;

    let headers = build_file_headers(
        object.content_type(),
        object.content_length(),
        object.e_tag(),
    );
    Ok((StatusCode::OK, headers, Body::empty()).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_file_ids() {
        assert!(is_valid_file_id("b56e8851-2f2b-491c-aded-3fb1c0a6de89"));
        assert!(is_valid_file_id("abc_123.png"));
        assert!(!is_valid_file_id(""));
        assert!(!is_valid_file_id("."));
        assert!(!is_valid_file_id(".."));
        assert!(!is_valid_file_id("a/b"));
        assert!(!is_valid_file_id("a\\b"));
        assert!(!is_valid_file_id("a b"));
        assert!(!is_valid_file_id("a\nb"));
    }

    #[test]
    fn safe_inline_types_omit_attachment_disposition() {
        for ct in [
            "image/png",
            "IMAGE/JPEG; charset=binary",
            "image/webp",
            "image/gif",
            "video/mp4",
        ] {
            let headers = build_file_headers(Some(ct), Some(68), Some("\"abc\""));
            assert_eq!(headers.get(X_CONTENT_TYPE_OPTIONS).unwrap(), "nosniff");
            assert_eq!(
                headers.get(CONTENT_SECURITY_POLICY).unwrap(),
                STATIC_FILE_CSP
            );
            assert_eq!(
                headers.get(CROSS_ORIGIN_RESOURCE_POLICY).unwrap(),
                "cross-origin"
            );
            assert_eq!(headers.get(CACHE_CONTROL).unwrap(), "private, no-store");
            assert_eq!(headers.get(CONTENT_LENGTH).unwrap(), "68");
            assert_eq!(headers.get(ETAG).unwrap(), "\"abc\"");
            assert!(
                headers.get(CONTENT_DISPOSITION).is_none(),
                "expected inline for {ct}"
            );
        }
    }

    #[test]
    fn active_and_unknown_types_are_forced_to_attachment() {
        for ct in [
            "text/html",
            "text/html; charset=utf-8",
            "image/svg+xml",
            "application/xhtml+xml",
            "application/xml",
            "text/xml",
            "text/javascript",
            "application/javascript",
            "binary/octet-stream",
            "application/octet-stream",
        ] {
            let headers = build_file_headers(Some(ct), None, None);
            assert_eq!(
                headers.get(CONTENT_DISPOSITION).unwrap(),
                "attachment",
                "expected attachment for {ct}"
            );
            assert_eq!(headers.get(X_CONTENT_TYPE_OPTIONS).unwrap(), "nosniff");
            assert_eq!(
                headers.get(CONTENT_SECURITY_POLICY).unwrap(),
                STATIC_FILE_CSP
            );
        }

        let default_headers = build_file_headers(None, None, None);
        assert_eq!(
            default_headers.get(CONTENT_TYPE).unwrap(),
            "application/octet-stream"
        );
        assert_eq!(
            default_headers.get(CONTENT_DISPOSITION).unwrap(),
            "attachment"
        );
    }
}
