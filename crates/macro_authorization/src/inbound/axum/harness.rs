use ::axum::{
    extract::FromRef,
    http::{HeaderMap, StatusCode, request::Parts},
};
use rootcause::Report;

use crate::{
    HarnessActingUserClaim, HarnessAuthentication, MacroAuthorizationError, MacroAuthorizationService,
};

use super::{
    MacroAuthorizationRejection, MacroAuthorizationState, log_authorization_failure, rejection,
    status_rejection,
};

/// Header carrying a harness authentication token.
pub use macro_auth::credential::HARNESS_TOKEN_HEADER;
/// Header carrying the Macro user ID a harness claims to act for.
pub const HARNESS_FOR_MACRO_USER_ID_HEADER: &str = "x-macro-harness-for-macro-user-id";
/// Header carrying the mention sender's validated Macro user credential (session or API token).
pub const HARNESS_ACTING_USER_CREDENTIAL_HEADER: &str = "x-macro-harness-acting-user-credential";

pub(super) async fn authorize_optional_harness_request<S, Svc>(
    parts: &Parts,
    state: &S,
) -> Result<Option<HarnessAuthentication>, MacroAuthorizationRejection>
where
    MacroAuthorizationState<Svc>: FromRef<S>,
    Svc: MacroAuthorizationService,
{
    let Some(token) = harness_token(&parts.headers)? else {
        return Ok(None);
    };
    let acting_user_claim = resolve_harness_acting_user_claim(&parts.headers, state).await?;
    let authorization = MacroAuthorizationState::<Svc>::from_ref(state);
    let harness = authorization
        .service
        .authorize_harness(&token, acting_user_claim)
        .await
        .map_err(harness_authorization_rejection)?;

    super::record_verified_harness(&harness);
    Ok(Some(harness))
}

async fn resolve_harness_acting_user_claim<S, Svc>(
    headers: &HeaderMap,
    state: &S,
) -> Result<HarnessActingUserClaim, MacroAuthorizationRejection>
where
    MacroAuthorizationState<Svc>: FromRef<S>,
    Svc: MacroAuthorizationService,
{
    let macro_user_id = harness_acting_user_id(headers)?;
    let credential = harness_acting_user_credential(headers)?;

    match (macro_user_id.as_deref(), credential.as_deref()) {
        (None, None) => Ok(HarnessActingUserClaim::default()),
        (Some(user_id), None) => Ok(HarnessActingUserClaim {
            macro_user_id: Some(user_id.to_owned()),
            verified_by_teammate_credential: false,
        }),
        (None, Some(_)) => Err(status_rejection(
            StatusCode::BAD_REQUEST,
            "harness acting-user credential requires x-macro-harness-for-macro-user-id",
        )),
        (Some(user_id), Some(jwt)) => {
            let authorization = MacroAuthorizationState::<Svc>::from_ref(state);
            let validated = authorization
                .service
                .authorize_identity(jwt)
                .await
                .map_err(harness_authorization_rejection)?;
            if validated.identity.user_id != user_id {
                return Err(status_rejection(StatusCode::FORBIDDEN, "forbidden"));
            }
            Ok(HarnessActingUserClaim {
                macro_user_id: Some(user_id.to_owned()),
                verified_by_teammate_credential: true,
            })
        }
    }
}

fn harness_token(headers: &HeaderMap) -> Result<Option<String>, MacroAuthorizationRejection> {
    let Some(header) = headers.get(HARNESS_TOKEN_HEADER) else {
        return Ok(None);
    };
    let token = header.to_str().map_err(|_| rejection("unauthorized"))?;
    if token.trim().is_empty() {
        return Err(rejection("unauthorized"));
    }

    Ok(Some(token.to_owned()))
}

fn harness_acting_user_id(
    headers: &HeaderMap,
) -> Result<Option<String>, MacroAuthorizationRejection> {
    headers
        .get(HARNESS_FOR_MACRO_USER_ID_HEADER)
        .map(|header| {
            header
                .to_str()
                .map(str::to_owned)
                .map_err(|_| status_rejection(StatusCode::BAD_REQUEST, "invalid harness claims"))
        })
        .transpose()
}

fn harness_acting_user_credential(
    headers: &HeaderMap,
) -> Result<Option<String>, MacroAuthorizationRejection> {
    headers
        .get(HARNESS_ACTING_USER_CREDENTIAL_HEADER)
        .map(|header| {
            header
                .to_str()
                .map(str::to_owned)
                .map_err(|_| {
                    status_rejection(StatusCode::BAD_REQUEST, "invalid harness acting-user credential")
                })
        })
        .transpose()
}

fn harness_authorization_rejection(
    error: Report<MacroAuthorizationError>,
) -> MacroAuthorizationRejection {
    let rejection = match error.current_context() {
        MacroAuthorizationError::CredentialsExpired
        | MacroAuthorizationError::InvalidCredentials => rejection("unauthorized"),
        MacroAuthorizationError::ActingUserNotAuthorized
        | MacroAuthorizationError::BotScopeNotAuthorized => {
            status_rejection(StatusCode::FORBIDDEN, "forbidden")
        }
        MacroAuthorizationError::Unavailable => {
            status_rejection(StatusCode::INTERNAL_SERVER_ERROR, "internal server error")
        }
    };
    log_authorization_failure(&error, "harness authorization failed");
    rejection
}