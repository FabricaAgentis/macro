//! Creating and deleting the agents a hosted computer comes and goes with.

use super::*;
use crate::domain::ports::{HarnessAgentCreation, HarnessAgentDeletion};

impl<R: BotRepo, B: MacroEventBroker + Clone, T: HarnessTeamAgents, C: McpAppCatalog>
    HarnessAgentCreation for BotServiceImpl<R, B, T, C>
{
    async fn create_harness_agent(
        &self,
        actor: MacroUserIdStr<'static>,
        req: CreateAgentRequest,
    ) -> Result<Agent, BotError> {
        self.insert_agent(actor, req).await
    }
}

impl<R: BotRepo, B: MacroEventBroker, T: HarnessTeamAgents, C: McpAppCatalog> HarnessAgentDeletion
    for BotServiceImpl<R, B, T, C>
{
    async fn delete_harness_agents(
        &self,
        actor: MacroUserIdStr<'static>,
        harness: HarnessId,
    ) -> Result<usize, BotError> {
        let deleted = self
            .repo
            .delete_harness_agents(harness)
            .await
            .map_err(|err| BotError::Repo(err.into()))?;

        for (bot_id, owner) in &deleted.bots {
            self.publish_bot_event(&BotMacroEvent::deleted(BotDeletedMetadata {
                bot_id: *bot_id,
                owner: owner.clone(),
                actor_user_id: actor.clone(),
            }));
        }
        self.announce_bot_membership(&actor, deleted.left_channel_ids)
            .await;

        Ok(deleted.bots.len())
    }
}
