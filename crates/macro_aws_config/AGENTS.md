# macro_aws_config

## What it is

Shared AWS SDK configuration for services. One config covers every client,
except S3 when an external endpoint is configured.

## Start here

- `src/lib.rs`: `get_macro_aws_config`, `s3_client`, `sqs_client`, and the
  presigned-URL rewrites.
- `src/s3_override.rs`: `MACRO_S3_*` selection. Unset means S3 stays on the
  shared config.
- `src/sqs_override.rs`: `MACRO_SQS_ENDPOINT_URL` selection. Unset means SQS stays on the
  shared config.

## Scope

- Owns: endpoint, credentials, and path-style for the AWS SDK clients this
  crate constructs, plus browser/internal URL rewrites for local presigned URLs.
- Not here: bucket names (each service's env var) and S3 event delivery
  (`document_upload_finalizer_handler`'s `s3_event_poller`).

## Gotchas

- `MACRO_S3_ENDPOINT_URL` changes only `s3_client`. Region comes from
  `MACRO_S3_REGION`, `AWS_REGION`, or `AWS_DEFAULT_REGION`; credentials use
  static `MACRO_S3_ACCESS_KEY_ID`/`MACRO_S3_SECRET_ACCESS_KEY` if both are set
  or the standard AWS credential chain if neither is set. DynamoDB and KMS
  keep `LOCAL_AWS_URL` or the default AWS config. SQS does the same unless
  `MACRO_SQS_ENDPOINT_URL` is set.
- Use `is_local_s3()` (not `is_local_aws()`) when deciding whether S3 itself is
  backed by LocalStack.
- While that endpoint is set, `transform_aws_url` does not rewrite presigned
  URLs onto the local proxy.
- `MACRO_S3_FORCE_PATH_STYLE` defaults to path-style when unset.
- `MACRO_SQS_ENDPOINT_URL` selects an SQS-compatible endpoint. Region comes from
  `MACRO_SQS_REGION`, `AWS_REGION`, or `AWS_DEFAULT_REGION`. Credentials use the
  standard AWS credential chain. SQS clients built through `sqs_client` or
  `sqs_sdk_config` then stop using `LOCAL_AWS_URL`.

## Checks

- `cargo test -p macro_aws_config --features s3,sqs`
