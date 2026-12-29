//! Optional SQS endpoint that does not follow the shared local AWS config.
//!
//! When `MACRO_SQS_ENDPOINT_URL` is unset, SQS uses the shared AWS config.
//! When it is set, SQS uses that endpoint and region with the standard AWS
//! credential provider chain, even if `LOCAL_AWS_URL` is also set.

use std::fmt;

use macro_env_var::maybe_env_var;

maybe_env_var! {
    /// SQS-compatible endpoint. Unset keeps the shared AWS config.
    struct MacroSqsEndpointUrl;
}

maybe_env_var! {
    /// Region signed into SQS requests when [`MacroSqsEndpointUrl`] is set.
    struct MacroSqsRegion;
}

maybe_env_var! {
    /// Standard AWS region fallback when `MACRO_SQS_REGION` is unset.
    struct AwsRegion;
}

maybe_env_var! {
    /// Legacy standard AWS region fallback when `MACRO_SQS_REGION` and `AWS_REGION` are unset.
    struct AwsDefaultRegion;
}

/// Inputs to [`select_sqs_endpoint`]. Empty strings count as unset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SqsEnv {
    /// `MACRO_SQS_ENDPOINT_URL`.
    pub endpoint_url: Option<String>,
    /// `MACRO_SQS_REGION`.
    pub region: Option<String>,
    /// `AWS_REGION` fallback when `MACRO_SQS_REGION` is unset.
    pub aws_region: Option<String>,
    /// `AWS_DEFAULT_REGION` fallback when `MACRO_SQS_REGION` and `AWS_REGION` are unset.
    pub aws_default_region: Option<String>,
}

/// Endpoint and region used when SQS does not follow the shared config.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SqsEndpointSelection {
    /// Custom SQS endpoint.
    pub endpoint_url: String,
    /// Signing region.
    pub region: String,
}

/// Why an external SQS endpoint could not be selected.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SqsConfigError {
    /// A required companion variable is missing.
    Missing {
        /// Environment variable name, or the accepted fallbacks.
        name: &'static str,
    },
}

impl fmt::Display for SqsConfigError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { name } => write!(formatter, "{name} must be set"),
        }
    }
}

impl std::error::Error for SqsConfigError {}

/// Read the SQS override from the process environment.
pub fn sqs_env_from_process() -> SqsEnv {
    SqsEnv {
        endpoint_url: MacroSqsEndpointUrl::new().map(|value| value.as_ref().to_owned()),
        region: MacroSqsRegion::new().map(|value| value.as_ref().to_owned()),
        aws_region: AwsRegion::new().map(|value| value.as_ref().to_owned()),
        aws_default_region: AwsDefaultRegion::new().map(|value| value.as_ref().to_owned()),
    }
}

/// Choose an SQS endpoint. `None` means the shared AWS config stays in use.
///
/// When `MACRO_SQS_ENDPOINT_URL` is set, the region comes from
/// `MACRO_SQS_REGION`, falling back to `AWS_REGION` or `AWS_DEFAULT_REGION`.
/// Credentials come from the standard AWS credential provider chain.
pub fn select_sqs_endpoint(env: &SqsEnv) -> Result<Option<SqsEndpointSelection>, SqsConfigError> {
    let Some(endpoint_url) = nonempty(env.endpoint_url.as_deref()) else {
        return Ok(None);
    };
    let region = nonempty(env.region.as_deref())
        .or_else(|| nonempty(env.aws_region.as_deref()))
        .or_else(|| nonempty(env.aws_default_region.as_deref()))
        .ok_or(SqsConfigError::Missing {
            name: "MACRO_SQS_REGION (or AWS_REGION)",
        })?;
    Ok(Some(SqsEndpointSelection {
        endpoint_url,
        region,
    }))
}

fn nonempty(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unset_endpoint_keeps_the_shared_config() {
        assert_eq!(select_sqs_endpoint(&SqsEnv::default()).unwrap(), None);
        assert_eq!(
            select_sqs_endpoint(&SqsEnv {
                endpoint_url: Some("  ".to_owned()),
                region: Some("example-region".to_owned()),
                ..SqsEnv::default()
            })
            .unwrap(),
            None
        );
    }

    #[test]
    fn endpoint_uses_its_region() {
        let selection = select_sqs_endpoint(&SqsEnv {
            endpoint_url: Some("https://sqs.example.test".to_owned()),
            region: Some("example-region".to_owned()),
            aws_region: Some("eu-west-1".to_owned()),
            aws_default_region: None,
        })
        .unwrap()
        .unwrap();
        assert_eq!(selection.endpoint_url, "https://sqs.example.test");
        assert_eq!(selection.region, "example-region");
    }

    #[test]
    fn endpoint_falls_back_to_standard_aws_region() {
        let selection = select_sqs_endpoint(&SqsEnv {
            endpoint_url: Some("https://sqs.example.test".to_owned()),
            region: None,
            aws_region: Some("eu-west-1".to_owned()),
            aws_default_region: Some("eu-central-1".to_owned()),
        })
        .unwrap()
        .unwrap();
        assert_eq!(selection.region, "eu-west-1");

        let selection = select_sqs_endpoint(&SqsEnv {
            endpoint_url: Some(" https://sqs.example.test ".to_owned()),
            region: Some(" ".to_owned()),
            aws_region: None,
            aws_default_region: Some("eu-central-1".to_owned()),
        })
        .unwrap()
        .unwrap();
        assert_eq!(selection.endpoint_url, "https://sqs.example.test");
        assert_eq!(selection.region, "eu-central-1");
    }

    #[test]
    fn endpoint_requires_a_region() {
        assert_eq!(
            select_sqs_endpoint(&SqsEnv {
                endpoint_url: Some("https://sqs.example.test".to_owned()),
                ..SqsEnv::default()
            }),
            Err(SqsConfigError::Missing {
                name: "MACRO_SQS_REGION (or AWS_REGION)",
            })
        );
    }
}
