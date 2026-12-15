//! Synthetic S3 `ObjectCreated` messages for an endpoint that cannot notify SQS.
//!
//! Browser uploads PUT a presigned URL and do not call the app again. LocalStack
//! fills that gap with a bucket notification. An external bucket has no such
//! notification, so this poller lists objects and publishes the same JSON the
//! existing consumers already parse.
//!
//! The first complete listing of a bucket only records markers. A copied bucket
//! must not be replayed. An object whose `LastModified` is at or after the
//! poller started is published during that first pass, because it appeared
//! while the process was running. Later passes publish any key whose marker
//! changed. Markers live in Redis (`REDIS_URI`) so a restart does not treat the
//! copy as new and does not drop an object already seen.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::Context as _;
use aws_sdk_s3::types::Object;
use macro_env_var::maybe_env_var;
use serde_json::json;
use tracing::Instrument;
use urlencoding::encode;

use crate::inbound::local_sqs::document_upload_finalizer_queue_url;

const POLL_INTERVAL: Duration = Duration::from_secs(5);

maybe_env_var! {
    struct MacroS3EventPoller;
}

maybe_env_var! {
    struct DocumentStorageBucket;
}

maybe_env_var! {
    struct StaticStorageBucket;
}

maybe_env_var! {
    struct RedisUri;
}

maybe_env_var! {
    struct MacroS3Region;
}

/// One bucket and the queue its object-created messages use today.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EventRoute {
    /// Bucket name, already rewritten by the process environment when needed.
    pub bucket: String,
    /// Queue URL or name the consumer passes to SQS.
    pub queue_url: String,
}

/// What to do with one listed object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectDecision {
    /// Marker already matches. Leave the queue alone.
    Skip,
    /// Record the marker and do not publish. Used for objects that predate the poller.
    Remember,
    /// Publish an object-created message, then record the marker.
    Publish,
}

/// `MACRO_S3_EVENT_POLLER` is `1` or `true`.
pub fn event_poller_enabled(value: Option<&str>) -> bool {
    matches!(
        value.map(str::trim).map(str::to_ascii_lowercase).as_deref(),
        Some("1") | Some("true")
    )
}

/// Stable identity for one object version. Quotes around an ETag are ignored.
pub fn marker_for(etag: &str, size: u64) -> String {
    let etag = etag.trim().trim_matches('"');
    if etag.is_empty() {
        format!("size:{size}")
    } else {
        etag.to_owned()
    }
}

/// Decide whether a listed object is new.
///
/// A matching marker always skips, including during the first pass, so a crash
/// after a successful publish does not publish that object again. Before the
/// bucket is bootstrapped, an object last modified before the poller started
/// (or with no timestamp) is only remembered.
pub fn decide_object(
    bootstrapped: bool,
    previous_marker: Option<&str>,
    marker: &str,
    last_modified_unix_ms: Option<i64>,
    poller_started_unix_ms: i64,
) -> ObjectDecision {
    if previous_marker == Some(marker) {
        return ObjectDecision::Skip;
    }
    let predates_poller =
        last_modified_unix_ms.is_none_or(|modified| modified < poller_started_unix_ms);
    if !bootstrapped && predates_poller {
        ObjectDecision::Remember
    } else {
        ObjectDecision::Publish
    }
}

/// S3 event key encoding that leaves `/` in place. The upload finalizer
/// percent-decodes the key, and the static-file consumer reads it as stored.
pub fn encode_event_key(key: &str) -> String {
    key.split('/')
        .map(|segment| encode(segment).into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

/// One object-created notification, shaped for both local consumers.
pub fn object_created_message(
    bucket: &str,
    key: &str,
    size: u64,
    etag: &str,
    event_time: &str,
    region: &str,
) -> String {
    let encoded_key = encode_event_key(key);
    json!({
        "Records": [{
            "eventVersion": "2.1",
            "eventSource": "aws:s3",
            "awsRegion": region,
            "eventTime": event_time,
            "eventName": "ObjectCreated:Put",
            "userIdentity": { "principalId": "external-s3" },
            "requestParameters": { "sourceIPAddress": "0.0.0.0" },
            "responseElements": {
                "x-amz-request-id": "external-s3-poller",
                "x-amz-id-2": "external-s3-poller"
            },
            "s3": {
                "s3SchemaVersion": "1.0",
                "configurationId": "macro-s3-event-poller",
                "bucket": {
                    "name": bucket,
                    "ownerIdentity": { "principalId": "external-s3" },
                    "arn": format!("arn:aws:s3:::{bucket}")
                },
                "object": {
                    "key": encoded_key,
                    "size": size,
                    "eTag": marker_for(etag, size),
                    "sequencer": marker_for(etag, size)
                }
            }
        }]
    })
    .to_string()
}

pub(crate) fn marker_key(bucket: &str, key: &str) -> String {
    format!("macro-s3-event:{bucket}:{key}")
}

pub(crate) fn bootstrap_key(bucket: &str) -> String {
    format!("macro-s3-event-boot:{bucket}")
}

/// Routes the local consumers already read.
///
/// Document storage goes to the upload-finalizer queue (search indexing for
/// PDFs runs after that worker handles the message). Static files go to the
/// queue `static_file_service` polls, when that bucket is configured. Other
/// buckets have no local SQS consumer of raw S3 notifications.
pub fn routes_from_parts(
    document_bucket: Option<&str>,
    document_queue_url: &str,
    static_bucket: Option<&str>,
    static_queue_url: &str,
) -> Result<Vec<EventRoute>, anyhow::Error> {
    let document_bucket = nonempty(document_bucket)
        .context("DOCUMENT_STORAGE_BUCKET must be set when MACRO_S3_EVENT_POLLER is enabled")?;
    let mut routes = vec![EventRoute {
        bucket: document_bucket,
        queue_url: document_queue_url.to_owned(),
    }];
    if let Some(bucket) = nonempty(static_bucket)
        && let Some(queue_url) = nonempty(Some(static_queue_url))
    {
        routes.push(EventRoute { bucket, queue_url });
    }
    Ok(routes)
}

fn nonempty(value: Option<&str>) -> Option<String> {
    let trimmed = value?.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_owned())
    }
}

/// Start the poller when `MACRO_S3_EVENT_POLLER` is `1` or `true`.
///
/// Returns immediately when the flag is unset. Requires `MACRO_S3_ENDPOINT_URL`
/// so a local bucket notification and this poller cannot both publish.
pub async fn start_if_enabled(sqs: aws_sdk_sqs::Client) -> Result<(), anyhow::Error> {
    let flag = MacroS3EventPoller::new();
    if !event_poller_enabled(flag.as_ref().map(|value| value.as_ref())) {
        return Ok(());
    }
    if !macro_aws_config::external_s3_configured() {
        anyhow::bail!(
            "MACRO_S3_EVENT_POLLER is set but MACRO_S3_ENDPOINT_URL is not; refusing to poll so local bucket notifications are not duplicated"
        );
    }

    let static_queue = macro_queues::StaticFileServiceS3EventQueueUrl::new();
    let routes = routes_from_parts(
        DocumentStorageBucket::new()
            .as_ref()
            .map(|value| value.as_ref()),
        &document_upload_finalizer_queue_url(),
        StaticStorageBucket::new()
            .as_ref()
            .map(|value| value.as_ref()),
        static_queue.as_str(),
    )?;
    let redis_uri =
        RedisUri::new().context("REDIS_URI must be set when MACRO_S3_EVENT_POLLER is enabled")?;
    let region = MacroS3Region::new()
        .as_ref()
        .map(|value| value.as_ref().trim().to_owned())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "us-east-1".to_owned());
    let s3 = macro_aws_config::s3_client().await;
    let started_ms = unix_ms(SystemTime::now());
    let redis_uri = redis_uri.as_ref().to_owned();

    tokio::spawn(async move {
        if let Err(error) = run_loop(s3, sqs, routes, redis_uri, region, started_ms).await {
            tracing::error!(error = ?error, "s3 event poller stopped");
        }
    });
    Ok(())
}

async fn run_loop(
    s3: aws_sdk_s3::Client,
    sqs: aws_sdk_sqs::Client,
    routes: Vec<EventRoute>,
    redis_uri: String,
    region: String,
    started_ms: i64,
) -> Result<(), anyhow::Error> {
    let client = redis::Client::open(redis_uri).context("opening redis for s3 event markers")?;
    loop {
        if let Err(error) = poll_once(&s3, &sqs, &client, &routes, &region, started_ms).await {
            tracing::warn!(error = ?error, "s3 event poll failed");
        }
        tokio::time::sleep(POLL_INTERVAL).await;
    }
}

async fn poll_once(
    s3: &aws_sdk_s3::Client,
    sqs: &aws_sdk_sqs::Client,
    redis: &redis::Client,
    routes: &[EventRoute],
    region: &str,
    started_ms: i64,
) -> Result<(), anyhow::Error> {
    let span = tracing::info_span!("s3.event_poll", buckets = routes.len());
    async move {
        let mut connection = redis
            .get_multiplexed_async_connection()
            .await
            .context("connecting to redis for s3 event markers")?;
        for route in routes {
            let stats = poll_bucket(s3, sqs, &mut connection, route, region, started_ms).await?;
            tracing::info!(
                bucket = %route.bucket,
                published = stats.published,
                remembered = stats.remembered,
                "polled s3 bucket for new objects"
            );
        }
        Ok(())
    }
    .instrument(span)
    .await
}

struct PollStats {
    published: u64,
    remembered: u64,
}

async fn poll_bucket(
    s3: &aws_sdk_s3::Client,
    sqs: &aws_sdk_sqs::Client,
    connection: &mut impl MarkerStore,
    route: &EventRoute,
    region: &str,
    started_ms: i64,
) -> Result<PollStats, anyhow::Error> {
    let mut stats = PollStats {
        published: 0,
        remembered: 0,
    };
    let boot_key = bootstrap_key(&route.bucket);
    let bootstrapped = connection.get(&boot_key).await?.as_deref() == Some("1");

    let mut continuation: Option<String> = None;
    loop {
        let mut request = s3.list_objects_v2().bucket(&route.bucket);
        if let Some(token) = &continuation {
            request = request.continuation_token(token);
        }
        let page = request
            .send()
            .await
            .with_context(|| format!("listing s3 bucket {}", route.bucket))?;

        for object in page.contents() {
            let decision = consider_object(
                sqs,
                connection,
                route,
                region,
                started_ms,
                bootstrapped,
                object,
            )
            .await?;
            match decision {
                ObjectDecision::Publish => stats.published += 1,
                ObjectDecision::Remember => stats.remembered += 1,
                ObjectDecision::Skip => {}
            }
        }

        match page.next_continuation_token() {
            Some(token) if !token.is_empty() => continuation = Some(token.to_owned()),
            _ => break,
        }
    }

    if !bootstrapped {
        connection.set(&boot_key, "1").await?;
    }
    Ok(stats)
}

async fn consider_object(
    sqs: &aws_sdk_sqs::Client,
    connection: &mut impl MarkerStore,
    route: &EventRoute,
    region: &str,
    started_ms: i64,
    bootstrapped: bool,
    object: &Object,
) -> Result<ObjectDecision, anyhow::Error> {
    let Some(key) = object.key().filter(|key| !key.is_empty()) else {
        return Ok(ObjectDecision::Skip);
    };
    let size = u64::try_from(object.size().unwrap_or(0)).unwrap_or(0);
    let marker = marker_for(object.e_tag().unwrap_or(""), size);
    let seen_key = marker_key(&route.bucket, key);
    let previous = connection.get(&seen_key).await?;
    let modified_ms = object.last_modified().and_then(|value| {
        let millis = value.secs().checked_mul(1000)?;
        millis.checked_add(i64::from(value.subsec_nanos()) / 1_000_000)
    });
    let decision = decide_object(
        bootstrapped,
        previous.as_deref(),
        &marker,
        modified_ms,
        started_ms,
    );

    match decision {
        ObjectDecision::Skip => Ok(ObjectDecision::Skip),
        ObjectDecision::Remember => {
            connection.set(&seen_key, &marker).await?;
            Ok(ObjectDecision::Remember)
        }
        ObjectDecision::Publish => {
            let event_time = modified_ms
                .map(|ms| format!("{ms}"))
                .unwrap_or_else(|| "0".to_owned());
            let body =
                object_created_message(&route.bucket, key, size, &marker, &event_time, region);
            sqs.send_message()
                .queue_url(&route.queue_url)
                .message_body(body)
                .send()
                .await
                .with_context(|| {
                    format!(
                        "publishing object-created for {}/{} to {}",
                        route.bucket, key, route.queue_url
                    )
                })?;
            connection.set(&seen_key, &marker).await?;
            Ok(ObjectDecision::Publish)
        }
    }
}

fn unix_ms(time: SystemTime) -> i64 {
    i64::try_from(
        time.duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_millis())
            .unwrap_or(0),
    )
    .unwrap_or(i64::MAX)
}

trait MarkerStore {
    async fn get(&mut self, key: &str) -> Result<Option<String>, anyhow::Error>;
    async fn set(&mut self, key: &str, value: &str) -> Result<(), anyhow::Error>;
}

impl MarkerStore for redis::aio::MultiplexedConnection {
    async fn get(&mut self, key: &str) -> Result<Option<String>, anyhow::Error> {
        redis::AsyncCommands::get(self, key)
            .await
            .with_context(|| format!("reading s3 event marker {key}"))
    }

    async fn set(&mut self, key: &str, value: &str) -> Result<(), anyhow::Error> {
        redis::AsyncCommands::set::<_, _, ()>(self, key, value)
            .await
            .with_context(|| format!("writing s3 event marker {key}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbound::s3_notification::object_created_events_from_body;

    #[test]
    fn poller_flag_accepts_one_and_true_only() {
        assert!(event_poller_enabled(Some("1")));
        assert!(event_poller_enabled(Some(" true ")));
        assert!(!event_poller_enabled(None));
        assert!(!event_poller_enabled(Some("0")));
        assert!(!event_poller_enabled(Some("yes")));
    }

    #[test]
    fn first_pass_remembers_existing_objects_and_publishes_new_ones() {
        let started = 1_000;
        assert_eq!(
            decide_object(false, None, "etag-a", Some(500), started),
            ObjectDecision::Remember
        );
        assert_eq!(
            decide_object(false, None, "etag-a", None, started),
            ObjectDecision::Remember
        );
        assert_eq!(
            decide_object(false, None, "etag-b", Some(1_000), started),
            ObjectDecision::Publish
        );
        assert_eq!(
            decide_object(false, Some("etag-a"), "etag-a", Some(500), started),
            ObjectDecision::Skip
        );
    }

    #[test]
    fn later_passes_publish_unseen_and_changed_objects_only() {
        assert_eq!(
            decide_object(true, None, "etag-a", Some(100), 1_000),
            ObjectDecision::Publish
        );
        assert_eq!(
            decide_object(true, Some("etag-a"), "etag-a", Some(2_000), 1_000),
            ObjectDecision::Skip
        );
        assert_eq!(
            decide_object(true, Some("etag-a"), "etag-b", Some(100), 1_000),
            ObjectDecision::Publish
        );
    }

    #[test]
    fn marker_strips_etag_quotes_and_falls_back_to_size() {
        assert_eq!(marker_for("\"abc\"", 4), "abc");
        assert_eq!(marker_for("  ", 9), "size:9");
    }

    #[test]
    fn synthetic_message_matches_the_upload_finalizer_parser() {
        let body = object_created_message(
            "doc-storage",
            "macro|user/doc/1",
            12,
            "\"abc\"",
            "1710000000000",
            "example-region",
        );
        let events = object_created_events_from_body(&body).unwrap();
        assert_eq!(events.len(), 1);
        assert_eq!(events[0].bucket, "doc-storage");
        assert_eq!(events[0].key, "macro|user/doc/1");
    }

    #[test]
    fn synthetic_message_has_the_fields_the_static_file_consumer_requires() {
        let body = object_created_message(
            "static-file-storage",
            "file/9c1d3a03-639e-4cc7-8a3a-681b19e70a64",
            20,
            "abc",
            "1710000000000",
            "example-region",
        );
        let parsed: serde_json::Value = serde_json::from_str(&body).unwrap();
        let record = &parsed["Records"][0];
        assert_eq!(record["eventName"], "ObjectCreated:Put");
        assert_eq!(record["eventSource"], "aws:s3");
        assert_eq!(record["s3"]["bucket"]["name"], "static-file-storage");
        assert_eq!(
            record["s3"]["object"]["key"],
            "file/9c1d3a03-639e-4cc7-8a3a-681b19e70a64"
        );
        assert_eq!(record["s3"]["object"]["eTag"], "abc");
        assert_eq!(record["s3"]["object"]["size"], 20);
        assert!(record["userIdentity"]["principalId"].is_string());
        assert!(record["responseElements"]["x-amz-request-id"].is_string());
        assert!(record["s3"]["object"]["sequencer"].is_string());
    }

    #[test]
    fn routes_require_the_document_bucket_and_include_static_files_when_set() {
        let routes = routes_from_parts(
            Some("external-doc-storage"),
            "http://localstack:4566/000000000000/document-upload-finalizer-queue",
            Some("external-static-file-storage"),
            "http://localstack:4566/000000000000/static-file-s3-event-notification-queue",
        )
        .unwrap();
        assert_eq!(
            routes,
            vec![
                EventRoute {
                    bucket: "external-doc-storage".to_owned(),
                    queue_url:
                        "http://localstack:4566/000000000000/document-upload-finalizer-queue"
                            .to_owned(),
                },
                EventRoute {
                    bucket: "external-static-file-storage".to_owned(),
                    queue_url:
                        "http://localstack:4566/000000000000/static-file-s3-event-notification-queue"
                            .to_owned(),
                },
            ]
        );

        assert!(routes_from_parts(None, "queue", None, "queue").is_err());
        let documents_only =
            routes_from_parts(Some("doc-storage"), "queue", Some("  "), "queue").unwrap();
        assert_eq!(documents_only.len(), 1);
    }
}
