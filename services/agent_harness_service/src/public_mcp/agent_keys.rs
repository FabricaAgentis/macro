//! The public MCP's user API key path, for agent teammates only: a key is
//! accepted only when `enable-agent-teammates` is on for the person who
//! invited its owner, as the brain checks. That check finds the inviter from
//! the owner's `team_agents` row, so a key whose owner has none (any person)
//! is refused by it too. Every other key holder signs in with a JWT or a
//! Macro API token.
//!
//! One exception, off by default: `MCP_USER_API_KEY_ALLOWED_USER` names one
//! Macro user id whose own keys are accepted as well, so a gateway can hold
//! that member's key server-side. Unset, empty or invalid keeps the
//! behaviour above. Keys of every other user, and delegated
//! account-manager keys, stay refused.

use std::{future::Future, pin::Pin};

use macro_user_id::user_id::MacroUserIdStr;
use mcp_auth_proxy::domain::user_api_keys::McpUserApiKeys;

use crate::anthropic_gateway::brain::BrainRollout;

#[cfg(test)]
mod test;

/// Environment variable naming the one user whose own API keys the public
/// MCP accepts besides agent teammates.
pub(crate) const ALLOWED_USER_ENV: &str = "MCP_USER_API_KEY_ALLOWED_USER";

/// User API keys of agent teammates with the rollout on, plus the own keys
/// of the one configured user.
pub(crate) struct AgentUserApiKeys<Keys> {
    keys: Keys,
    rollout: BrainRollout,
    allowed_user: Option<MacroUserIdStr<'static>>,
}

impl<Keys> AgentUserApiKeys<Keys> {
    pub(crate) fn new(keys: Keys, rollout: BrainRollout) -> Self {
        Self::with_allowed_user(
            keys,
            rollout,
            std::env::var(ALLOWED_USER_ENV).ok().as_deref(),
        )
    }

    fn with_allowed_user(keys: Keys, rollout: BrainRollout, configured: Option<&str>) -> Self {
        Self {
            keys,
            rollout,
            allowed_user: parse_allowed_user(configured),
        }
    }
}

/// The configured user, or `None` (unchanged behaviour) when the value is
/// unset, blank, or not a Macro user id.
fn parse_allowed_user(configured: Option<&str>) -> Option<MacroUserIdStr<'static>> {
    let value = configured?.trim();
    if value.is_empty() {
        return None;
    }
    match MacroUserIdStr::try_from(value.to_owned()) {
        Ok(user) => Some(user),
        Err(_) => {
            tracing::warn!(
                "{ALLOWED_USER_ENV} is not a Macro user id; the public MCP keeps accepting agent teammate keys only"
            );
            None
        }
    }
}

impl<Keys: McpUserApiKeys> McpUserApiKeys for AgentUserApiKeys<Keys> {
    fn user<'a>(
        &'a self,
        key: &'a str,
    ) -> Pin<Box<dyn Future<Output = Option<MacroUserIdStr<'static>>> + Send + 'a>> {
        Box::pin(async move {
            // Delegated account-manager keys are already refused by `keys`.
            let user = self.keys.user(key).await?;
            if self.allowed_user.as_ref() == Some(&user) {
                return Some(user);
            }
            if !self.rollout.enabled(&user).await {
                return None;
            }
            Some(user)
        })
    }
}
