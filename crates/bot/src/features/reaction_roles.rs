//! Panels give out roles. New panels use buttons: pressing one grants the role
//! (or, if you already have it, offers to remove it), and every answer is
//! ephemeral so only the member sees it. Panels created earlier with plain
//! reactions keep working: react to get the role, un-react to lose it.

use rolebot_core::emoji;
use rolebot_core::repo::ReactionRoleRepo;
use serenity::all::{
    ButtonStyle, ChannelId, ComponentInteraction, Context, CreateActionRow, CreateAllowedMentions,
    CreateButton, CreateInteractionResponse, CreateInteractionResponseMessage, GatewayIntents,
    GuildId,
    MessageId, Reaction, RoleId,
};
use serenity::async_trait;

use crate::Feature;

pub struct ReactionRoles {
    repo: ReactionRoleRepo,
}

impl ReactionRoles {
    pub fn new(repo: ReactionRoleRepo) -> Self {
        Self { repo }
    }

    /// Resolve (guild, user, role) for a reaction, or `None` if it isn't ours.
    async fn resolve(
        &self,
        ctx: &Context,
        reaction: &Reaction,
    ) -> Option<(GuildId, serenity::all::UserId, RoleId)> {
        let guild_id = reaction.guild_id?;
        let user_id = reaction.user_id?;

        // Ignore the bot's own reactions (it seeds every panel with them).
        if user_id == ctx.cache.current_user().id {
            return None;
        }
        if reaction.member.as_ref().is_some_and(|m| m.user.bot) {
            return None;
        }

        let key = emoji::key(&reaction.emoji)?;
        match self.repo.find_role(reaction.message_id.get(), &key).await {
            Ok(Some(role)) => Some((guild_id, user_id, RoleId::new(role))),
            Ok(None) => None,
            Err(err) => {
                tracing::error!(%err, "reaction role lookup failed");
                None
            }
        }
    }
}

/// `custom_id` of a panel button: `rr:<emoji key>`.
pub const PANEL_PREFIX: &str = "rr:";
/// `custom_id` of the "remove" button in an ephemeral reply: `rx:<message id>:<emoji key>`.
const REMOVE_PREFIX: &str = "rx:";

impl ReactionRoles {
    async fn reply(
        &self,
        ctx: &Context,
        interaction: &ComponentInteraction,
        content: String,
        components: Vec<CreateActionRow>,
        update: bool,
    ) {
        // Role mentions are shown in the text but must not ping anyone.
        let message = CreateInteractionResponseMessage::new()
            .content(content)
            .ephemeral(true)
            .components(components)
            .allowed_mentions(CreateAllowedMentions::new());
        let response = if update {
            CreateInteractionResponse::UpdateMessage(message)
        } else {
            CreateInteractionResponse::Message(message)
        };
        if let Err(err) = interaction.create_response(&ctx.http, response).await {
            tracing::warn!(%err, "failed to answer button interaction");
        }
    }

    async fn role_for(&self, message_id: u64, key: &str) -> Option<RoleId> {
        match self.repo.find_role(message_id, key).await {
            Ok(role) => role.map(RoleId::new),
            Err(err) => {
                tracing::error!(%err, "reaction role lookup failed");
                None
            }
        }
    }

    /// A panel button was pressed.
    async fn press(&self, ctx: &Context, interaction: &ComponentInteraction, key: &str) {
        let (Some(guild), Some(member)) = (interaction.guild_id, interaction.member.as_ref())
        else {
            return;
        };
        let Some(role) = self.role_for(interaction.message.id.get(), key).await else {
            self.reply(ctx, interaction, "這個按鈕已經失效了。".into(), vec![], false)
                .await;
            return;
        };

        if member.roles.contains(&role) {
            let remove = CreateButton::new(format!(
                "{REMOVE_PREFIX}{}:{key}",
                interaction.message.id.get()
            ))
            .label("移除身分組")
            .style(ButtonStyle::Danger);
            self.reply(
                ctx,
                interaction,
                format!("你已擁有 <@&{role}> 身分組。想移除的話，請按下方按鈕。"),
                vec![CreateActionRow::Buttons(vec![remove])],
                false,
            )
            .await;
            return;
        }

        let result = ctx
            .http
            .add_member_role(guild, interaction.user.id, role, Some("Role panel: button pressed"))
            .await;
        let text = match result {
            Ok(()) => format!("你已取得 <@&{role}> 身分組。"),
            Err(err) => {
                tracing::warn!(%err, %guild, %role, "failed to add role (check the bot's role is above it and it has Manage Roles)");
                format!("無法給你 <@&{role}> 身分組，請聯絡管理員（機器人需要「管理身分組」權限，且它的身分組要排在該身分組上方）。")
            }
        };
        self.reply(ctx, interaction, text, vec![], false).await;
    }

    /// The "remove" button inside an ephemeral reply was pressed.
    async fn remove(&self, ctx: &Context, interaction: &ComponentInteraction, rest: &str) {
        let Some(guild) = interaction.guild_id else {
            return;
        };
        let Some((message_id, key)) = rest.split_once(':') else {
            return;
        };
        let Some(role) = self
            .role_for(message_id.parse().unwrap_or(0), key)
            .await
        else {
            self.reply(ctx, interaction, "這個按鈕已經失效了。".into(), vec![], true)
                .await;
            return;
        };

        let result = ctx
            .http
            .remove_member_role(guild, interaction.user.id, role, Some("Role panel: removed by user"))
            .await;
        let text = match result {
            Ok(()) => format!("已移除你的 <@&{role}> 身分組。"),
            Err(err) => {
                tracing::warn!(%err, %guild, %role, "failed to remove role");
                format!("無法移除 <@&{role}> 身分組，請聯絡管理員。")
            }
        };
        self.reply(ctx, interaction, text, vec![], true).await;
    }
}

#[async_trait]
impl Feature for ReactionRoles {
    fn name(&self) -> &'static str {
        "reaction-roles"
    }

    fn intents(&self) -> GatewayIntents {
        GatewayIntents::GUILD_MESSAGE_REACTIONS | GatewayIntents::GUILD_MESSAGES
    }

    async fn on_component(&self, ctx: &Context, interaction: &ComponentInteraction) {
        let id = interaction.data.custom_id.as_str();
        if let Some(key) = id.strip_prefix(PANEL_PREFIX) {
            self.press(ctx, interaction, key).await;
        } else if let Some(rest) = id.strip_prefix(REMOVE_PREFIX) {
            self.remove(ctx, interaction, rest).await;
        }
    }

    async fn on_reaction_add(&self, ctx: &Context, reaction: &Reaction) {
        let Some((guild, user, role)) = self.resolve(ctx, reaction).await else {
            return;
        };

        if let Err(err) = ctx
            .http
            .add_member_role(guild, user, role, Some("Reaction role: reaction added"))
            .await
        {
            tracing::warn!(%err, %guild, %user, %role, "failed to add role (check the bot's role is above it and it has Manage Roles)");
        }
    }

    async fn on_reaction_remove(&self, ctx: &Context, reaction: &Reaction) {
        let Some((guild, user, role)) = self.resolve(ctx, reaction).await else {
            return;
        };

        if let Err(err) = ctx
            .http
            .remove_member_role(guild, user, role, Some("Reaction role: reaction removed"))
            .await
        {
            tracing::warn!(%err, %guild, %user, %role, "failed to remove role");
        }
    }

    async fn on_message_delete(
        &self,
        _ctx: &Context,
        _channel_id: ChannelId,
        message_id: MessageId,
        _guild_id: Option<GuildId>,
    ) {
        match self.repo.delete_by_message(message_id.get()).await {
            Ok(true) => {
                tracing::info!(%message_id, "panel message deleted on Discord; record removed")
            }
            Ok(false) => {}
            Err(err) => tracing::error!(%err, "failed to clean up deleted panel"),
        }
    }
}
