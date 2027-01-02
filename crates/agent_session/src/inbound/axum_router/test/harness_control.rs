use super::*;
use macro_authorization::HARNESS_ACTING_USER_CREDENTIAL_HEADER;
use crate::domain::error::Result as SessionResult;
use crate::domain::ports::{AcceptedControl, ControlDisposition, QueuedControl};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use entity_access::domain::models::{
    AccessError, AccessLevel, CallChannelInfo, EntityPermission, EntityType, TeamRole,
    UserTeamInfo,
};
use entity_access::domain::ports::EntityAccessService;
use macro_user_id::lowercased::Lowercase;
use macro_user_id::user_id::MacroUserId;
use shared_entity_registry::OwnedPurgeOutcome;
use std::sync::Arc;
use tower::ServiceExt;

const SESSION: Uuid = Uuid::from_u128(0x5E551);

#[derive(Clone)]
struct HarnessControlSessions {
    harness_id: harness_id::HarnessId,
    owner: MacroUserIdStr<'static>,
}

impl AgentSessionNotificationRecipient for HarnessControlSessions {
    async fn control_event(
        &self,
        _: AgentSessionId,
        _: ControlEvent,
    ) -> SessionResult<AcceptedControl> {
        Ok(AcceptedControl {
            action_id: AgentActionId::mint(),
            disposition: ControlDisposition::Sent,
        })
    }
    async fn queued_controls(&self, _: AgentSessionId) -> SessionResult<Vec<QueuedControl>> {
        unreachable!()
    }
    async fn edit_queued_control(
        &self,
        _: AgentSessionId,
        _: AgentActionId,
        _: String,
        _: Option<MacroUserIdStr<'static>>,
        _: crate::domain::model::PrompterKind,
    ) -> SessionResult<()> {
        unreachable!()
    }
    async fn remove_queued_control(
        &self,
        _: AgentSessionId,
        _: AgentActionId,
        _: Option<MacroUserIdStr<'static>>,
    ) -> SessionResult<()> {
        unreachable!()
    }
    async fn steer_queued_control(
        &self,
        _: AgentSessionId,
        _: AgentActionId,
        _: Option<MacroUserIdStr<'static>>,
    ) -> SessionResult<()> {
        unreachable!()
    }
    async fn set_sandbox_size(&self, _: AgentSessionId, _: SandboxSize) -> SessionResult<()> {
        unreachable!()
    }
    async fn session_harness(
        &self,
        _: AgentSessionId,
    ) -> SessionResult<Option<harness_id::HarnessId>> {
        Ok(Some(self.harness_id))
    }
    async fn session_owner(&self, _: AgentSessionId) -> SessionResult<Owner> {
        Ok(Owner::User(self.owner.clone()))
    }
    async fn delete_user_sessions(&self, _: MacroUserIdStr<'static>) -> SessionResult<()> {
        unreachable!()
    }
    async fn session_deleted(&self, _: AgentSessionId) -> SessionResult<()> {
        unreachable!()
    }
    async fn purge_owned_session(
        &self,
        _: AgentSessionId,
        _: &Owner,
    ) -> SessionResult<OwnedPurgeOutcome> {
        unreachable!()
    }
}

#[derive(Clone)]
struct FakeAccess {
    level: Option<AccessLevel>,
}

impl EntityAccessService for FakeAccess {
    async fn generate_entity_access_receipt<T: entity_access::domain::models::RequiredPermission>(
        &self,
        _user_id: &MacroUserId<Lowercase<'_>>,
        _user_org_id: Option<i64>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<
        entity_access::domain::models::EntityAccessReceipt<T>,
        AccessError,
    > {
        panic!("unexpected generate_entity_access_receipt")
    }
    async fn generate_bot_entity_access_receipt<
        T: entity_access::domain::models::RequiredPermission,
    >(
        &self,
        _bot_id: BotId,
        _scope: entity_access::domain::models::BotAccessScope,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<
        entity_access::domain::models::EntityAccessReceipt<T>,
        AccessError,
    > {
        panic!("unexpected generate_bot_entity_access_receipt")
    }
    async fn get_access_level(
        &self,
        _user_id: Option<&MacroUserId<Lowercase<'_>>>,
        entity_id: &str,
        entity_type: EntityType,
    ) -> Result<Option<AccessLevel>, AccessError> {
        assert_eq!(entity_id, SESSION.to_string());
        assert_eq!(entity_type, EntityType::AgentSession);
        Ok(self.level)
    }
    async fn check_access(
        &self,
        _user_id: Option<&MacroUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
        _required_level: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        panic!("unexpected check_access")
    }
    async fn check_public_access(
        &self,
        _entity_id: &str,
        _entity_type: EntityType,
        _required_level: AccessLevel,
    ) -> Result<AccessLevel, AccessError> {
        panic!("unexpected check_public_access")
    }
    async fn get_entity_permission(
        &self,
        user_id: Option<&MacroUserId<Lowercase<'_>>>,
        entity_id: &str,
        entity_type: EntityType,
        _user_org_id: Option<i64>,
    ) -> Result<EntityPermission, AccessError> {
        let access_level = self
            .get_access_level(user_id, entity_id, entity_type)
            .await?
            .ok_or(AccessError::Unauthorized)?;
        Ok(EntityPermission::AccessLevel { access_level })
    }
    async fn get_crm_entity_permission_with_team(
        &self,
        _user_id: Option<&MacroUserId<Lowercase<'_>>>,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<(EntityPermission, Uuid, TeamRole), AccessError> {
        panic!("unexpected get_crm_entity_permission_with_team")
    }
    async fn get_users_by_entity(
        &self,
        _entity_id: &str,
        _entity_type: EntityType,
    ) -> Result<Vec<MacroUserIdStr<'static>>, AccessError> {
        panic!("unexpected get_users_by_entity")
    }
    async fn get_call_channel(
        &self,
        _call_id: &Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        panic!("unexpected get_call_channel")
    }
    async fn get_call_channel_by_channel_id(
        &self,
        _channel_id: &Uuid,
    ) -> Result<Option<CallChannelInfo>, AccessError> {
        panic!("unexpected get_call_channel_by_channel_id")
    }
    async fn get_user_team(
        &self,
        _user_id: &MacroUserId<Lowercase<'_>>,
    ) -> Result<Option<UserTeamInfo>, AccessError> {
        panic!("unexpected get_user_team")
    }
}

async fn control_as_harness(
    session_owner: &str,
    acting_user: &str,
    credential: Option<&str>,
) -> StatusCode {
    let auth = MacroAuthorizationServiceImpl::new(
        FakeJwtValidator,
        InternalAuthConfig {
            api_key: "test-internal-key".into(),
            default_user_id: None,
        },
        SelfBotAuthorizer,
        NoUserApiKeyAuthorizer,
    )
    .with_harness_authorizer(harness_authorizer());
    let recipient = Arc::new(HarnessControlSessions {
        harness_id: harness_id::HarnessId::TEST_A,
        owner: MacroUserIdStr::try_from(session_owner.to_owned()).unwrap(),
    });
    let router: Router = agent_session_control_router(AgentSessionControlState::new(
        recipient,
        Arc::new(FakeAccess {
            level: Some(AccessLevel::Edit),
        }),
        MacroAuthorizationState::new(Arc::new(auth)),
    ));
    let mut request = Request::post(format!("/{SESSION}/control"))
        .header(header::CONTENT_TYPE, "application/json")
        .header(HARNESS_TOKEN_HEADER, HARNESS_TOKEN)
        .header(HARNESS_FOR_MACRO_USER_ID_HEADER, acting_user);
    if let Some(credential) = credential {
        request = request.header(HARNESS_ACTING_USER_CREDENTIAL_HEADER, credential);
    }
    router
        .oneshot(
            request
                .body(Body::from(r#"{"type":"prompt","prompt":"go"}"#))
                .unwrap(),
        )
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn an_owners_harness_may_control_the_owners_session_on_that_binding() {
    assert_eq!(
        control_as_harness(OWNER, OWNER, None).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_harness_may_control_a_teammates_session_when_forwarding_that_teammate() {
    assert_eq!(
        control_as_harness(MEMBER, MEMBER, Some(MEMBER)).await,
        StatusCode::OK
    );
}

#[tokio::test]
async fn a_harness_may_not_control_a_teammates_session_with_the_owners_acting_user() {
    assert_eq!(
        control_as_harness(MEMBER, OWNER, None).await,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn an_owner_may_not_control_a_teammates_session_with_only_a_forwarded_user_id() {
    assert_eq!(
        control_as_harness(MEMBER, MEMBER, None).await,
        StatusCode::FORBIDDEN
    );
}

#[tokio::test]
async fn a_harness_may_not_control_a_strangers_session_on_that_binding() {
    assert_eq!(
        control_as_harness(STRANGER, STRANGER, Some(STRANGER)).await,
        StatusCode::FORBIDDEN
    );
}