use feature_flags::{FlagSnapshot, outbound::fake::FakeFeatureFlags};

use super::*;

const AGENT: &str = "macro|sam-rivera-abc123@agents.macro.invalid";
const PERSON: &str = "macro|person@example.com";

fn user(id: &str) -> MacroUserIdStr<'static> {
    MacroUserIdStr::try_from(id.to_owned()).unwrap()
}

/// Every key belongs to the account named by the key itself.
struct KeysOf;

impl McpUserApiKeys for KeysOf {
    fn user<'a>(
        &'a self,
        key: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<MacroUserIdStr<'static>>> + Send + 'a>> {
        Box::pin(async move { MacroUserIdStr::try_from(key.to_owned()).ok() })
    }
}

/// The rollout on or off for [`PERSON`], who invited [`AGENT`], and the
/// other way round for the agent's own account.
fn keys(creator_rollout_on: bool) -> AgentUserApiKeys<KeysOf> {
    let mut creators = agent_credentials::FakeAgentCreators::default();
    creators.set(user(AGENT), user(PERSON));
    let mut flags = FakeFeatureFlags::default();
    flags.set(
        user(PERSON),
        Ok(FlagSnapshot::new([(
            agent_credentials::AGENT_TEAMMATES_FLAG.to_owned(),
            feature_flags::FlagValue::Boolean(creator_rollout_on),
        )])),
    );
    flags.set(
        user(AGENT),
        Ok(FlagSnapshot::new([(
            agent_credentials::AGENT_TEAMMATES_FLAG.to_owned(),
            feature_flags::FlagValue::Boolean(!creator_rollout_on),
        )])),
    );
    AgentUserApiKeys::new(KeysOf, BrainRollout::new(creators, flags))
}

#[tokio::test]
async fn an_agent_with_the_rollout_on_for_its_creator_signs_in_with_its_own_key() {
    assert_eq!(keys(true).user(AGENT).await, Some(user(AGENT)));
}

#[tokio::test]
async fn a_person_or_an_agent_with_the_rollout_off_for_its_creator_is_refused() {
    // The rollout is on for the person, but they are no agent teammate.
    assert_eq!(keys(true).user(PERSON).await, None);
    assert_eq!(keys(false).user(AGENT).await, None);
    // No flag provider: closed.
    let unflagged = AgentUserApiKeys::new(KeysOf, BrainRollout::default());
    assert_eq!(unflagged.user(AGENT).await, None);
}

const CONFIGURED: &str = "macro|configured-member@example.com";
const CONFIGURED_TWO: &str = "macro|second-configured@example.com";
const OTHER: &str = "macro|other-person@example.com";

fn configured_keys(configured: Option<&str>) -> AgentUserApiKeys<KeysOf> {
    // Rollout off for everyone: only the configured user can get through.
    AgentUserApiKeys::with_allowed_user(KeysOf, BrainRollout::default(), configured)
}

#[tokio::test]
async fn without_configuration_the_configured_user_is_refused_like_before() {
    assert_eq!(configured_keys(None).user(CONFIGURED).await, None);
    assert_eq!(configured_keys(Some("")).user(CONFIGURED).await, None);
    assert_eq!(configured_keys(Some("   ")).user(CONFIGURED).await, None);
}

#[tokio::test]
async fn the_configured_users_own_key_is_accepted() {
    assert_eq!(
        configured_keys(Some(CONFIGURED)).user(CONFIGURED).await,
        Some(user(CONFIGURED))
    );
    // Surrounding whitespace and letter case do not change the user.
    assert_eq!(
        configured_keys(Some("  macro|Configured-Member@example.com "))
            .user(CONFIGURED)
            .await,
        Some(user(CONFIGURED))
    );
}

#[tokio::test]
async fn another_users_key_is_refused_when_a_user_is_configured() {
    assert_eq!(configured_keys(Some(CONFIGURED)).user(OTHER).await, None);
    assert_eq!(configured_keys(Some(CONFIGURED)).user(PERSON).await, None);
}

#[tokio::test]
async fn several_configured_users_accept_only_their_own_keys() {
    let configured = format!("{CONFIGURED}, {CONFIGURED_TWO}, , ");
    let keys = configured_keys(Some(&configured));
    assert_eq!(keys.user(CONFIGURED).await, Some(user(CONFIGURED)));
    assert_eq!(keys.user(CONFIGURED_TWO).await, Some(user(CONFIGURED_TWO)));
    assert_eq!(keys.user(OTHER).await, None);
}

#[tokio::test]
async fn an_invalid_configuration_keeps_the_previous_behaviour() {
    for invalid in ["not-a-user-id", "macro|", "@example.com", "macro|a|b"] {
        assert_eq!(configured_keys(Some(invalid)).user(CONFIGURED).await, None);
        assert_eq!(configured_keys(Some(invalid)).user(invalid).await, None);
    }
    // Agent teammates with the rollout on still sign in.
    let mut keys = keys(true);
    keys.allowed_users = parse_allowed_users(Some("not-a-user-id"));
    assert_eq!(keys.user(AGENT).await, Some(user(AGENT)));
    // A valid id before an invalid token still allows that user.
    assert_eq!(
        configured_keys(Some(&format!("{CONFIGURED}, not-a-user-id")))
            .user(CONFIGURED)
            .await,
        Some(user(CONFIGURED))
    );
}

/// Delegated account-manager keys resolve to nobody in the shared authorizer.
struct NoOwnKeys;

impl McpUserApiKeys for NoOwnKeys {
    fn user<'a>(
        &'a self,
        _key: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<MacroUserIdStr<'static>>> + Send + 'a>> {
        Box::pin(async move { None })
    }
}

#[tokio::test]
async fn a_delegated_account_manager_key_is_refused_for_the_configured_user() {
    let keys =
        AgentUserApiKeys::with_allowed_user(NoOwnKeys, BrainRollout::default(), Some(CONFIGURED));
    assert_eq!(keys.user("delegated-key").await, None);
}

#[tokio::test]
async fn agent_teammates_keep_signing_in_when_a_user_is_configured() {
    let mut with_agent = keys(true);
    with_agent.allowed_users = parse_allowed_users(Some(CONFIGURED));
    assert_eq!(with_agent.user(AGENT).await, Some(user(AGENT)));
    let mut without_rollout = keys(false);
    without_rollout.allowed_users = parse_allowed_users(Some(CONFIGURED));
    assert_eq!(without_rollout.user(AGENT).await, None);
}
