//! Optional S3 endpoint that does not follow the shared local AWS config.
//!
//! When `MACRO_S3_ENDPOINT_URL` is unset, S3 uses [`crate::get_macro_aws_config`]
//! like every other client. When it is set, only the S3 client uses that
//! endpoint, region, and access key. SQS, DynamoDB, and KMS stay on the shared
//! config, including a local endpoint.

use std::fmt;

use macro_env_var::maybe_env_var;

use crate::LocalAwsUrl;

maybe_env_var! {
    /// S3-compatible endpoint. Unset keeps the shared AWS config.
    struct MacroS3EndpointUrl;
}

maybe_env_var! {
    /// Region signed into S3 requests when [`MacroS3EndpointUrl`] is set.
    struct MacroS3Region;
}

maybe_env_var! {
    /// Access key for [`MacroS3EndpointUrl`]. Not the shared test credentials.
    struct MacroS3AccessKeyId;
}

maybe_env_var! {
    /// Secret key for [`MacroS3EndpointUrl`].
    struct MacroS3SecretAccessKey;
}

maybe_env_var! {
    /// `1`/`true` or `0`/`false`. Unset uses path-style for a custom endpoint.
    struct MacroS3ForcePathStyle;
}

/// How the S3 client should obtain credentials.
#[derive(Clone, PartialEq, Eq)]
pub enum S3CredentialSource {
    /// The shared AWS config, which uses test credentials when `LOCAL_AWS_URL` is set.
    Shared,
    /// The access key pair from `MACRO_S3_ACCESS_KEY_ID` and `MACRO_S3_SECRET_ACCESS_KEY`.
    Static {
        /// Access key id.
        access_key_id: String,
        /// Secret access key.
        secret_access_key: String,
    },
}

impl fmt::Debug for S3CredentialSource {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Shared => formatter.write_str("Shared"),
            Self::Static { .. } => formatter.write_str("Static { <redacted> }"),
        }
    }
}

/// Resolved S3 client settings. Other AWS clients ignore this.
#[derive(Clone, PartialEq, Eq)]
pub struct S3ClientSelection {
    /// Custom endpoint. `None` means the shared config's endpoint.
    pub endpoint_url: Option<String>,
    /// Signing region.
    pub region: String,
    /// Credential source. `Shared` must not be replaced with the static key pair.
    pub credentials: S3CredentialSource,
    /// Passed to the S3 client's path-style switch.
    pub force_path_style: bool,
    /// When true, presigned URLs are rewritten for the local browser proxy.
    pub rewrite_presigned_urls: bool,
}

impl fmt::Debug for S3ClientSelection {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("S3ClientSelection")
            .field("endpoint_url", &self.endpoint_url)
            .field("region", &self.region)
            .field("credentials", &self.credentials)
            .field("force_path_style", &self.force_path_style)
            .field("rewrite_presigned_urls", &self.rewrite_presigned_urls)
            .finish()
    }
}

/// Inputs to [`select_s3_client`]. Empty strings count as unset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct S3Env {
    /// `LOCAL_AWS_URL`.
    pub local_aws_url: Option<String>,
    /// `MACRO_S3_ENDPOINT_URL`.
    pub endpoint_url: Option<String>,
    /// `MACRO_S3_REGION`.
    pub region: Option<String>,
    /// `MACRO_S3_ACCESS_KEY_ID`.
    pub access_key_id: Option<String>,
    /// `MACRO_S3_SECRET_ACCESS_KEY`.
    pub secret_access_key: Option<String>,
    /// `MACRO_S3_FORCE_PATH_STYLE`.
    pub force_path_style: Option<String>,
}

/// Why an external S3 endpoint could not be selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum S3ConfigError {
    /// A required companion of `MACRO_S3_ENDPOINT_URL` is missing.
    Missing {
        /// Environment variable name.
        name: &'static str,
    },
    /// `MACRO_S3_FORCE_PATH_STYLE` is neither true nor false.
    InvalidForcePathStyle {
        /// The raw value.
        value: String,
    },
}

impl fmt::Display for S3ConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { name } => {
                write!(
                    formatter,
                    "{name} must be set when MACRO_S3_ENDPOINT_URL is set"
                )
            }
            Self::InvalidForcePathStyle { value } => {
                write!(
                    formatter,
                    "MACRO_S3_FORCE_PATH_STYLE must be 1, true, 0, or false (got {value})"
                )
            }
        }
    }
}

impl std::error::Error for S3ConfigError {}

/// Whether `MACRO_S3_ENDPOINT_URL` is set to a non-empty value.
pub fn external_s3_configured() -> bool {
    MacroS3EndpointUrl::new().is_some_and(|value| !value.as_ref().trim().is_empty())
}

/// Read the S3 override and the shared local URL from the process environment.
pub fn s3_env_from_process() -> S3Env {
    S3Env {
        local_aws_url: LocalAwsUrl::new().map(|value| value.as_ref().trim().to_owned()),
        endpoint_url: MacroS3EndpointUrl::new().map(|value| value.as_ref().to_owned()),
        region: MacroS3Region::new().map(|value| value.as_ref().to_owned()),
        access_key_id: MacroS3AccessKeyId::new().map(|value| value.as_ref().to_owned()),
        secret_access_key: MacroS3SecretAccessKey::new().map(|value| value.as_ref().to_owned()),
        force_path_style: MacroS3ForcePathStyle::new().map(|value| value.as_ref().to_owned()),
    }
}

/// Choose S3 settings. An unset endpoint leaves the shared AWS config unchanged.
pub fn select_s3_client(env: &S3Env) -> Result<S3ClientSelection, S3ConfigError> {
    let local_aws_url = nonempty(env.local_aws_url.as_deref());
    let Some(endpoint_url) = nonempty(env.endpoint_url.as_deref()) else {
        let local = local_aws_url.is_some();
        return Ok(S3ClientSelection {
            endpoint_url: None,
            region: "us-east-1".to_owned(),
            credentials: S3CredentialSource::Shared,
            force_path_style: local,
            rewrite_presigned_urls: local,
        });
    };

    let region = required("MACRO_S3_REGION", env.region.as_deref())?;
    let access_key_id = required("MACRO_S3_ACCESS_KEY_ID", env.access_key_id.as_deref())?;
    let secret_access_key = required(
        "MACRO_S3_SECRET_ACCESS_KEY",
        env.secret_access_key.as_deref(),
    )?;

    Ok(S3ClientSelection {
        endpoint_url: Some(endpoint_url),
        region,
        credentials: S3CredentialSource::Static {
            access_key_id,
            secret_access_key,
        },
        force_path_style: parse_force_path_style(env.force_path_style.as_deref())?,
        rewrite_presigned_urls: false,
    })
}

/// Browser-facing presigned URL. An external S3 endpoint is left unchanged so
/// the browser talks to that host, even when `LOCAL_AWS_URL` is also set.
pub(crate) fn rewrite_presigned_url(
    url: &str,
    external_s3: bool,
    local_aws: bool,
    public_url: Option<&str>,
) -> String {
    if external_s3 || !local_aws {
        return url.to_owned();
    }
    crate::transform_local_url(url, public_url)
}

/// `LOCAL_AWS_URL` still selects the endpoint for every non-S3 client.
pub fn shared_aws_uses_local_endpoint(local_aws_url: Option<&str>) -> bool {
    nonempty(local_aws_url).is_some()
}

fn required(name: &'static str, value: Option<&str>) -> Result<String, S3ConfigError> {
    nonempty(value).ok_or(S3ConfigError::Missing { name })
}

fn nonempty(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

fn parse_force_path_style(value: Option<&str>) -> Result<bool, S3ConfigError> {
    let Some(value) = nonempty(value) else {
        return Ok(true);
    };
    match value.to_ascii_lowercase().as_str() {
        "1" | "true" => Ok(true),
        "0" | "false" => Ok(false),
        _ => Err(S3ConfigError::InvalidForcePathStyle { value }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn external_env() -> S3Env {
        S3Env {
            local_aws_url: Some("http://localstack:4566".to_owned()),
            endpoint_url: Some("https://s3.example.test".to_owned()),
            region: Some("example-region".to_owned()),
            access_key_id: Some("access-key".to_owned()),
            secret_access_key: Some("secret-key".to_owned()),
            force_path_style: None,
        }
    }

    #[test]
    fn unset_endpoint_keeps_the_shared_local_config() {
        let selection = select_s3_client(&S3Env {
            local_aws_url: Some("http://localstack:4566".to_owned()),
            ..S3Env::default()
        })
        .unwrap();

        assert_eq!(selection.endpoint_url, None);
        assert_eq!(selection.region, "us-east-1");
        assert_eq!(selection.credentials, S3CredentialSource::Shared);
        assert!(selection.force_path_style);
        assert!(selection.rewrite_presigned_urls);
        assert!(shared_aws_uses_local_endpoint(Some(
            "http://localstack:4566"
        )));
    }

    #[test]
    fn blank_endpoint_is_unset() {
        let selection = select_s3_client(&S3Env {
            endpoint_url: Some("  ".to_owned()),
            ..S3Env::default()
        })
        .unwrap();

        assert_eq!(selection.credentials, S3CredentialSource::Shared);
        assert!(!selection.force_path_style);
        assert!(!selection.rewrite_presigned_urls);
    }

    #[test]
    fn external_endpoint_uses_its_own_credentials_and_skips_url_rewrite() {
        let selection = select_s3_client(&external_env()).unwrap();

        assert_eq!(
            selection.endpoint_url.as_deref(),
            Some("https://s3.example.test")
        );
        assert_eq!(selection.region, "example-region");
        assert_eq!(
            selection.credentials,
            S3CredentialSource::Static {
                access_key_id: "access-key".to_owned(),
                secret_access_key: "secret-key".to_owned(),
            }
        );
        assert!(selection.force_path_style);
        assert!(!selection.rewrite_presigned_urls);
        assert!(shared_aws_uses_local_endpoint(
            external_env().local_aws_url.as_deref()
        ));
    }

    #[test]
    fn external_endpoint_requires_region_and_both_keys() {
        for field in ["region", "access_key_id", "secret_access_key"] {
            let mut env = external_env();
            match field {
                "region" => env.region = None,
                "access_key_id" => env.access_key_id = Some(" ".to_owned()),
                "secret_access_key" => env.secret_access_key = None,
                _ => unreachable!(),
            }
            assert!(select_s3_client(&env).is_err(), "{field}");
        }
    }

    #[test]
    fn force_path_style_accepts_booleans_and_rejects_other_text() {
        let mut env = external_env();
        env.force_path_style = Some("false".to_owned());
        assert!(!select_s3_client(&env).unwrap().force_path_style);

        env.force_path_style = Some("0".to_owned());
        assert!(!select_s3_client(&env).unwrap().force_path_style);

        env.force_path_style = Some("true".to_owned());
        assert!(select_s3_client(&env).unwrap().force_path_style);

        env.force_path_style = Some("maybe".to_owned());
        assert!(matches!(
            select_s3_client(&env),
            Err(S3ConfigError::InvalidForcePathStyle { .. })
        ));
    }

    #[test]
    fn external_presigned_url_is_not_rewritten_to_the_local_proxy() {
        let input = "https://s3.example.test/doc-storage/key?X-Amz-Signature=abc";
        let rewritten = rewrite_presigned_url(input, true, true, Some("http://localhost:4566"));
        assert_eq!(rewritten, input);
    }

    #[test]
    fn local_presigned_url_is_still_rewritten_without_an_external_endpoint() {
        let input = "http://localstack:4566/doc-storage/key?x-id=PutObject";
        let rewritten = rewrite_presigned_url(input, false, true, None);
        assert_eq!(
            rewritten,
            "http://localhost:4566/doc-storage/key?x-id=PutObject"
        );
    }
}
