//! A team bot can act for any member, so writes that issue a credential or
//! widen what it does belong to the team owner.

use super::*;
use crate::domain::ports::AgentDmEligibility;

async fn team_with_roles(pool: &PgPool) -> anyhow::Result<Uuid> {
    let team_id = macro_uuid::generate_uuid_v7();
    insert_team_user(pool, team_id, TEAM_OWNER, "owner").await?;
    insert_team_user(pool, team_id, TEAM_ADMIN, "admin").await?;
    insert_team_user(pool, team_id, TEAM_MEMBER, "member").await?;

    Ok(team_id)
}

fn token_req() -> CreateBotTokenRequest {
    CreateBotTokenRequest {
        label: None,
        expires_at: None,
    }
}

fn rename_req() -> PatchBotRequest {
    PatchBotRequest {
        name: Some("Renamed".to_string()),
        handle: None,
        description: None,
        avatar_url: None,
        has_agent: None,
    }
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn only_the_team_owner_mints_tokens_for_and_edits_a_team_bot(
    pool: PgPool,
) -> anyhow::Result<()> {
    let team_id = team_with_roles(&pool).await?;
    let channel_id = Uuid::new_v4();
    insert_channel_member(&pool, channel_id, TEAM_MEMBER).await?;
    let service = service(&pool);
    let mut request = create_agent_req("member-made", AgentChannelScope::All);
    request.team_id = Some(team_id);
    // Having created the bot gives no say over it without owning the team.
    let bot = service
        .create_agent(user_id(TEAM_MEMBER), request)
        .await?
        .bot;

    for caller in [TEAM_MEMBER, TEAM_ADMIN] {
        let refused = [
            service
                .create_token(user_id(caller), bot.id, token_req())
                .await
                .map(drop),
            service
                .patch_bot(user_id(caller), bot.id, rename_req())
                .await
                .map(drop),
            service
                .patch_agent(user_id(caller), bot.id, PatchAgentRequest::default())
                .await
                .map(drop),
            service
                .update_agent(user_id(caller), bot.id, {
                    let mut update = update_agent_req("member-made", AgentChannelScope::All);
                    update.team_id = Some(team_id);
                    update
                })
                .await
                .map(drop),
            service
                .add_bot_to_channel(channel_member_receipt(caller, channel_id), bot.id)
                .await,
            service
                .editable_agent(user_id(caller), bot.id)
                .await
                .map(drop),
        ];
        for result in refused {
            assert!(
                matches!(result, Err(BotError::Unauthorized)),
                "{caller}: {result:?}"
            );
        }

        // Reading and messaging the team's agent stays open to members.
        service.get_bot(user_id(caller), bot.id).await?;
        service.authorize_agent_dm(user_id(caller), bot.id).await?;
    }

    service.editable_agent(user_id(TEAM_OWNER), bot.id).await?;
    service
        .patch_bot(user_id(TEAM_OWNER), bot.id, rename_req())
        .await?;
    service
        .patch_agent(user_id(TEAM_OWNER), bot.id, PatchAgentRequest::default())
        .await?;
    service
        .add_bot_to_channel(channel_member_receipt(TEAM_OWNER, channel_id), bot.id)
        .await?;
    let minted = service
        .create_token(user_id(TEAM_OWNER), bot.id, token_req())
        .await?;

    // The minted token authenticates as the bot.
    assert_eq!(
        service
            .authenticate_token(&minted.bearer_token)
            .await?
            .bot_id,
        bot.id
    );
    Ok(())
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn only_the_team_owner_creates_a_team_bot_or_moves_a_bot_into_the_team(
    pool: PgPool,
) -> anyhow::Result<()> {
    let team_id = team_with_roles(&pool).await?;
    let channel_id = Uuid::new_v4();
    insert_channel_member(&pool, channel_id, TEAM_ADMIN).await?;
    let service = service(&pool);

    let mut team_bot = create_req("admin-team-bot");
    team_bot.team_id = Some(team_id);
    let refused = service.create_bot(user_id(TEAM_ADMIN), team_bot).await;
    assert!(matches!(refused, Err(BotError::Unauthorized)));

    let mut scoped = create_channel_scoped_req("admin-scoped-bot");
    scoped.team_id = Some(team_id);
    let refused = service
        .create_channel_scoped_bot(user_id(TEAM_ADMIN), channel_id, scoped)
        .await;
    assert!(matches!(refused, Err(BotError::Unauthorized)));

    // A personal bot stays its owner's, until it would become the team's.
    for caller in [TEAM_MEMBER, TEAM_ADMIN] {
        let personal = service
            .create_agent(
                user_id(caller),
                create_agent_req("personal", AgentChannelScope::All),
            )
            .await?
            .bot;
        service
            .create_token(user_id(caller), personal.id, token_req())
            .await?;
        service
            .patch_bot(user_id(caller), personal.id, rename_req())
            .await?;

        let mut share = update_agent_req("personal", AgentChannelScope::All);
        share.team_id = Some(team_id);
        let refused = service
            .update_agent(user_id(caller), personal.id, share)
            .await;
        assert!(matches!(refused, Err(BotError::Unauthorized)), "{caller}");

        service.delete_bot(user_id(caller), personal.id).await?;
    }

    let personal = service
        .create_agent(
            user_id(TEAM_OWNER),
            create_agent_req("owner-personal", AgentChannelScope::All),
        )
        .await?
        .bot;
    let mut share = update_agent_req("owner-personal", AgentChannelScope::All);
    share.team_id = Some(team_id);
    let shared = service
        .update_agent(user_id(TEAM_OWNER), personal.id, share)
        .await?;
    assert_eq!(shared.bot.owner, Some(BotOwner::Team { team_id }));
    Ok(())
}

#[sqlx::test(migrator = "MACRO_DB_MIGRATIONS")]
async fn only_the_team_owner_binds_a_team_agent_to_a_harness(pool: PgPool) -> anyhow::Result<()> {
    let team_id = team_with_roles(&pool).await?;
    let harness = insert_team_harness(&pool, team_id).await?;
    let service = service(&pool);
    let mut request = macrod_agent_req("bound", Some(harness));
    request.team_id = Some(team_id);

    for caller in [TEAM_MEMBER, TEAM_ADMIN] {
        let refused = service.create_agent(user_id(caller), request.clone()).await;
        assert!(matches!(refused, Err(BotError::Unauthorized)), "{caller}");
    }

    let created = service.create_agent(user_id(TEAM_OWNER), request).await?;
    assert_eq!(created.harness_id, Some(harness));
    Ok(())
}
