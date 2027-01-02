//! Harness acting-user authorization on the DSS harness routes.

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use chrono::Utc;
    use harnesses::domain::models::{ClaudeMode, Harness, HarnessAccess, HarnessOwner};
    use harnesses::domain::ports::MockHarnessService;
    use harnesses::inbound::axum_router::{HarnessesRouterState, harnesses_router};
    use harness_id::HarnessId;
    use macro_authorization::{
        HarnessAuthorizationOwner, HarnessAuthorizationRepo,
        HarnessAuthorizerService, HarnessTokenAuthorization, HARNESS_ACTING_USER_CREDENTIAL_HEADER,
        HARNESS_FOR_MACRO_USER_ID_HEADER, HARNESS_TOKEN_HEADER,
        InternalAuthConfig, JwtValidator, MacroAuthorizationError, MacroAuthorizationServiceImpl,
        MacroAuthorizationState, NoBotAuthorizer, NoUserApiKeyAuthorizer, ResolvedBotActingUser,
        ValidatedCredential, ValidatedIdentity,
    };
    use macro_user_id::user_id::MacroUserIdStr;
    use rootcause::Report;
    use tower::ServiceExt;
    use uuid::Uuid;

    const HARNESS_TOKEN: &str = "mhns_dss_test";
    const OWNER: &str = "macro|owner@example.com";
    const MEMBER: &str = "macro|member@example.com";
    const STRANGER: &str = "macro|stranger@example.com";
    const TOKEN_ID: Uuid = Uuid::from_u128(0xD55);

    #[derive(Clone)]
    struct TestHarnessRepo;

    impl HarnessAuthorizationRepo for TestHarnessRepo {
        type Err = &'static str;

        async fn find_valid_harness_token(
            &self,
            token: &str,
        ) -> Result<Option<HarnessTokenAuthorization>, Self::Err> {
            if token != HARNESS_TOKEN {
                return Ok(None);
            }
            Ok(Some(HarnessTokenAuthorization {
                harness_id: HarnessId::TEST_A,
                token_id: TOKEN_ID,
                owner: HarnessAuthorizationOwner::User {
                    user_id: OWNER.to_owned(),
                },
                created_by: OWNER.to_owned(),
            }))
        }

        async fn mark_harness_token_used(&self, token_id: Uuid) -> Result<(), Self::Err> {
            assert_eq!(token_id, TOKEN_ID);
            Ok(())
        }

        async fn find_user(
            &self,
            macro_user_id: &str,
        ) -> Result<Option<ResolvedBotActingUser>, Self::Err> {
            if macro_user_id != OWNER && macro_user_id != MEMBER && macro_user_id != STRANGER {
                return Ok(None);
            }
            Ok(Some(ResolvedBotActingUser {
                macro_user_id: MacroUserIdStr::try_from(macro_user_id.to_owned()).unwrap(),
                fusion_user_id: "fusion-owner".to_owned(),
                organization_id: None,
            }))
        }

        async fn user_may_use_harness(
            &self,
            _harness_id: HarnessId,
            macro_user_id: &str,
        ) -> Result<bool, Self::Err> {
            Ok(macro_user_id == MEMBER)
        }
    }

    #[derive(Clone, Default)]
    struct Validator;

    impl JwtValidator for Validator {
        fn validate_credential(
            &self,
            jwt: &str,
        ) -> Result<ValidatedCredential, Report<MacroAuthorizationError>> {
            Ok(ValidatedCredential {
                origin: macro_authorization::CredentialOrigin::Session,
                identity: ValidatedIdentity {
                    agent_id: None,
                    agent_via: None,
                    routine_id: None,
                    user_id: jwt.to_owned(),
                    fusion_user_id: "fusion-user".to_owned(),
                    organization_id: None,
                    permissions: None,
                },
            })
        }
    }

    fn sample_harness() -> Harness {
        Harness {
            id: HarnessId::TEST_A,
            allow_permission_bypass: false,
            kind: "macrod".to_owned(),
            name: "desk".to_owned(),
            owner: HarnessOwner::User {
                user_id: OWNER.to_owned(),
            },
            access: HarnessAccess::None,
            shared_team_ids: Vec::new(),
            created_by: OWNER.to_owned(),
            created_at: Utc::now(),
            updated_at: Utc::now(),
            connected: false,
            last_connected_at: None,
            computer_id: None,
            team_agent_user_id: None,
            claude_mode: ClaudeMode::MacroCredits,
        }
    }

    fn router(service: MockHarnessService) -> axum::Router {
        let authorization = MacroAuthorizationState::new(Arc::new(
            MacroAuthorizationServiceImpl::new(
                Validator,
                InternalAuthConfig {
                    api_key: "test-internal-key".to_owned(),
                    default_user_id: None,
                },
                NoBotAuthorizer,
                NoUserApiKeyAuthorizer,
            )
            .with_harness_authorizer(HarnessAuthorizerService::new(TestHarnessRepo)),
        ));
        harnesses_router(HarnessesRouterState::new(service, authorization))
    }

    fn get_self_harness(acting_user: Option<&str>, credential: Option<&str>) -> Request<Body> {
        let mut builder = Request::get("/harnesses/me");
        builder = builder.header(HARNESS_TOKEN_HEADER, HARNESS_TOKEN);
        if let Some(acting_user) = acting_user {
            builder = builder.header(HARNESS_FOR_MACRO_USER_ID_HEADER, acting_user);
        }
        if let Some(credential) = credential {
            builder = builder.header(HARNESS_ACTING_USER_CREDENTIAL_HEADER, credential);
        }
        builder.body(Body::empty()).unwrap()
    }

    #[tokio::test]
    async fn harness_acting_as_the_owner_reaches_the_self_harness_endpoint() {
        let mut service = MockHarnessService::new();
        service
            .expect_get_self()
            .times(1)
            .returning(|_| Box::pin(async { Ok(sample_harness()) }));

        let response = router(service)
            .oneshot(get_self_harness(Some(OWNER), None))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn harness_forwarding_a_teammate_with_a_verified_credential_reaches_the_endpoint() {
        let mut service = MockHarnessService::new();
        service
            .expect_get_self()
            .times(1)
            .returning(|_| Box::pin(async { Ok(sample_harness()) }));

        let response = router(service)
            .oneshot(get_self_harness(Some(MEMBER), Some(MEMBER)))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn harness_forwarding_another_user_without_a_grant_is_refused() {
        let service = MockHarnessService::new();

        let response = router(service)
            .oneshot(get_self_harness(Some(STRANGER), Some(STRANGER)))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn harness_forwarding_a_teammate_without_a_verified_credential_is_refused() {
        let service = MockHarnessService::new();

        let response = router(service)
            .oneshot(get_self_harness(Some(MEMBER), None))
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }
}