#![deny(missing_docs)]

//! This crate creates a standard way to make AWS configs.

pub use aws_config::SdkConfig;
use macro_env_var::maybe_env_var;

mod s3_override;
mod sqs_override;

pub use s3_override::{
    S3ClientSelection, S3ConfigError, S3CredentialSource, S3Env, external_s3_configured,
    external_s3_endpoint_url, select_s3_client, shared_aws_uses_local_endpoint,
};
pub use sqs_override::{SqsConfigError, SqsEndpointSelection, SqsEnv, select_sqs_endpoint};

maybe_env_var! {
    #[derive(Clone)]
    pub struct LocalAwsUrl;
}

maybe_env_var! {
    /// Browser-facing LocalStack endpoint, including any reverse-proxy path prefix.
    #[derive(Clone)]
    pub struct LocalAwsPublicUrl;
}

/// Creates an S3 client.
///
/// `MACRO_S3_ENDPOINT_URL`, when set, selects that endpoint, `MACRO_S3_REGION`,
/// and the `MACRO_S3_ACCESS_KEY_ID` / `MACRO_S3_SECRET_ACCESS_KEY` pair instead
/// of the shared config. Other clients stay on [`get_macro_aws_config`].
/// `MACRO_S3_FORCE_PATH_STYLE` overrides path-style for that endpoint; unset
/// uses path-style. A missing companion variable panics: the client signature
/// is infallible, and a half-configured external endpoint must not silently
/// fall back to the shared credentials.
#[cfg(feature = "s3")]
pub async fn s3_client() -> aws_sdk_s3::Client {
    let selection = select_s3_client(&s3_override::s3_env_from_process())
        .unwrap_or_else(|error| panic!("S3 client configuration is invalid: {error}"));
    s3_client_from_selection(selection).await
}

#[cfg(feature = "s3")]
async fn s3_client_from_selection(selection: S3ClientSelection) -> aws_sdk_s3::Client {
    match selection.credentials {
        S3CredentialSource::Shared => {
            let s3_config = aws_sdk_s3::config::Builder::from(&get_macro_aws_config().await)
                .force_path_style(selection.force_path_style)
                .build();
            aws_sdk_s3::Client::from_conf(s3_config)
        }
        S3CredentialSource::DefaultChain => {
            // `select_s3_client` only returns `DefaultChain` with an endpoint.
            let endpoint = selection
                .endpoint_url
                .expect("default-chain S3 credentials include an endpoint");
            let sdk_config = aws_config::defaults(aws_config::BehaviorVersion::latest())
                .region(aws_sdk_s3::config::Region::new(selection.region))
                .endpoint_url(endpoint)
                .load()
                .await;
            let s3_config = aws_sdk_s3::config::Builder::from(&sdk_config)
                .force_path_style(selection.force_path_style)
                .build();
            aws_sdk_s3::Client::from_conf(s3_config)
        }
        S3CredentialSource::Static {
            access_key_id,
            secret_access_key,
        } => {
            // `select_s3_client` only returns static credentials with an endpoint.
            let endpoint = selection
                .endpoint_url
                .expect("static S3 credentials include an endpoint");
            let config = aws_sdk_s3::config::Builder::new()
                .behavior_version(aws_sdk_s3::config::BehaviorVersion::latest())
                .region(aws_sdk_s3::config::Region::new(selection.region))
                .credentials_provider(aws_sdk_s3::config::Credentials::new(
                    access_key_id,
                    secret_access_key,
                    None,
                    None,
                    "macro-s3",
                ))
                .endpoint_url(endpoint)
                .force_path_style(selection.force_path_style)
                .build();
            aws_sdk_s3::Client::from_conf(config)
        }
    }
}

/// Creates an SQS client.
///
/// MACRO_SQS_ENDPOINT_URL, when set, selects that endpoint and region and
/// uses the standard AWS credential provider chain. Otherwise SQS uses
/// get_macro_aws_config, including LOCAL_AWS_URL when that is set.
/// S3 overrides do not apply here.
#[cfg(feature = "sqs")]
pub async fn sqs_client() -> aws_sdk_sqs::Client {
    let shared = get_macro_aws_config().await;
    aws_sdk_sqs::Client::new(&sqs_sdk_config(&shared).await)
}

/// AWS config for an SQS client.
///
/// When MACRO_SQS_ENDPOINT_URL is unset, returns shared unchanged, so a
/// local endpoint still serves SQS. When it is set, returns a config for that
/// endpoint and region using the standard credential provider chain, and does
/// not use LOCAL_AWS_URL. A missing region panics: a half-configured
/// endpoint must not silently fall back to the shared credentials.
pub async fn sqs_sdk_config(shared: &aws_config::SdkConfig) -> aws_config::SdkConfig {
    let selection = sqs_override::select_sqs_endpoint(&sqs_override::sqs_env_from_process())
        .unwrap_or_else(|error| panic!("SQS client configuration is invalid: {error}"));
    let Some(selection) = selection else {
        return shared.clone();
    };
    aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region(aws_config::Region::new(selection.region))
        .endpoint_url(selection.endpoint_url)
        .load()
        .await
}

/// Creates a aws_config to use.
/// If you provide `LOCAL_AWS_URL` environment variable we create a local aws
/// config with test credentials.
/// Otherwise we load normally.
pub async fn get_macro_aws_config() -> aws_config::SdkConfig {
    if let Some(local_aws_url) = LocalAwsUrl::new() {
        local_aws_config(local_aws_url.as_ref()).await
    } else {
        aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region("us-east-1")
            .load()
            .await
    }
}

/// Creates an AWS SDK config pointed at a LocalStack endpoint.
pub async fn local_aws_config(local_aws_url: &str) -> aws_config::SdkConfig {
    aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region("us-east-1")
        .test_credentials()
        .endpoint_url(local_aws_url)
        .load()
        .await
}

/// Returns if the aws config is local or not
pub fn is_local_aws() -> bool {
    LocalAwsUrl::new().is_some()
}

/// Returns whether S3 operations target a local endpoint (`LOCAL_AWS_URL`)
/// rather than AWS or an external S3-compatible endpoint (`MACRO_S3_ENDPOINT_URL`).
pub fn is_local_s3() -> bool {
    is_local_aws() && !external_s3_configured()
}

/// internal method to transform the local aws url
fn transform_local_url(url: &str, public_url: Option<&str>) -> String {
    // NOTE: it is ok to use expect as this is only run locally
    let parsed = url::Url::parse(url).expect("valid url");
    let host = parsed.host_str().unwrap();
    let port = parsed.port().unwrap_or(4566);
    let path = parsed.path();
    let query = parsed.query().map(|q| format!("?{q}")).unwrap_or_default();

    let origin = public_url
        .map(|url| url.trim_end_matches('/').to_owned())
        .unwrap_or_else(|| format!("http://localhost:{port}"));

    // Path-style LocalStack URLs generated inside Docker use `localstack` as
    // the host, which the browser on the host machine cannot resolve. Keep the
    // existing path (`/{bucket}/{key}`) and use the browser-facing origin.
    if host == "localstack" || host == "localhost" {
        return format!("{origin}{path}{query}");
    }

    // hostname should be in the form {asset}.localstack or {asset}.localhost;
    // any other endpoint (a test's own, by address) is reachable as it is.
    let Some(asset) = host
        .strip_suffix(".localstack")
        .or_else(|| host.strip_suffix(".localhost"))
    else {
        return url.to_owned();
    };

    format!("{origin}/{asset}{path}{query}")
}

/// Transforms a localstack url into one that will work within the app.
///
/// For example, presigned urls for localstack come out as `http://{BUCKET_NAME}.localstack:{PORT}`
/// but we need them to be formulated as `http://localhost:{PORT}/bucket-name`.
/// `LOCAL_AWS_PUBLIC_URL`, when set by the local stack, supplies the browser-facing
/// endpoint so named instances can use their HTTPS storage proxy.
///
/// When `MACRO_S3_ENDPOINT_URL` is set, the URL is returned unchanged so the
/// browser can reach that endpoint directly.
pub fn transform_aws_url(url: &str) -> String {
    let public_url = LocalAwsPublicUrl::new();
    s3_override::rewrite_presigned_url(
        url,
        external_s3_configured(),
        is_local_aws(),
        public_url.as_ref().map(|url| url.as_ref()),
    )
}

/// internal method to transform a browser-facing local url into one reachable
/// from inside the docker network
fn transform_internal_url(url: &str, local_aws_url: &str, public_url: Option<&str>) -> String {
    // NOTE: it is ok to use expect as this is only run locally
    let parsed = url::Url::parse(url).expect("valid url");
    let host = parsed.host_str().unwrap();
    let path = parsed.path();
    let query = parsed.query().map(|q| format!("?{q}")).unwrap_or_default();

    // The HTTPS app proxy exposes storage below a path prefix. Match only
    // that configured endpoint and remove its prefix before calling S3.
    if let Some(public) = public_url.and_then(|url| url::Url::parse(url).ok())
        && parsed.origin() == public.origin()
        && let Some(key) = path.strip_prefix(&format!("{}/", public.path().trim_end_matches('/')))
    {
        return format!("{}/{key}{query}", local_aws_url.trim_end_matches('/'));
    }

    // Browser-facing local URLs use `localhost`, which inside a container
    // resolves to the container itself. Use the SDK endpoint, including its
    // internal port, so service-to-service fetches reach LocalStack. Leave any other
    // host untouched.
    if host == "localhost" || host == "localstack" {
        return format!("{}{path}{query}", local_aws_url.trim_end_matches('/'));
    }

    url.to_string()
}

/// Transforms a browser-facing local URL into one reachable from inside the
/// app's own containers when fetching an object server-side.
///
/// The inverse of [`transform_aws_url`]: remove the configured public endpoint's
/// origin and proxy prefix so container clients reach LocalStack directly.
/// Legacy localhost URLs are also supported. No-op outside local AWS.
pub fn transform_aws_url_for_internal_fetch(url: &str) -> String {
    if let Some(local_aws_url) = LocalAwsUrl::new() {
        let public_url = LocalAwsPublicUrl::new();
        return transform_internal_url(
            url,
            local_aws_url.as_ref(),
            public_url.as_ref().map(|url| url.as_ref()),
        );
    }
    url.to_string()
}

#[cfg(test)]
mod test;
