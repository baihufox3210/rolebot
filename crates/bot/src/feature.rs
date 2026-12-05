use serenity::all::{
    ChannelId, CommandInteraction, ComponentInteraction, Context, CreateAllowedMentions,
    CreateCommand, CreateInteractionResponse, CreateInteractionResponseMessage, GatewayIntents,
    GuildId, Message, MessageId, Reaction, Ready,
};
use serenity::async_trait;

/// Send an immediate reply to a slash command. Mentions are shown but never pinged.
pub async fn respond(
    ctx: &Context,
    command: &CommandInteraction,
    message: CreateInteractionResponseMessage,
) {
    let message = message.allowed_mentions(CreateAllowedMentions::new());
    let response = CreateInteractionResponse::Message(message);
    if let Err(err) = command.create_response(&ctx.http, response).await {
        tracing::warn!(%err, command = %command.data.name, "failed to answer slash command");
    }
}

/// A self-contained bot behaviour. Override only the events you care about.
#[async_trait]
pub trait Feature: Send + Sync {
    /// Short name used in logs.
    fn name(&self) -> &'static str;

    /// Gateway intents this feature needs on top of `GUILDS`.
    fn intents(&self) -> GatewayIntents {
        GatewayIntents::empty()
    }

    async fn on_ready(&self, _ctx: &Context, _ready: &Ready) {}

    async fn on_reaction_add(&self, _ctx: &Context, _reaction: &Reaction) {}

    async fn on_reaction_remove(&self, _ctx: &Context, _reaction: &Reaction) {}

    /// A button on one of the bot's messages was pressed.
    async fn on_component(&self, _ctx: &Context, _interaction: &ComponentInteraction) {}

    /// Slash commands this feature owns. The dispatcher registers them all at once on ready.
    fn commands(&self) -> Vec<CreateCommand> {
        Vec::new()
    }

    /// A message was posted in a guild or DM (bots included).
    async fn on_message(&self, _ctx: &Context, _message: &Message) {}

    /// One of this feature's slash commands was invoked.
    async fn on_command(&self, _ctx: &Context, _command: &CommandInteraction) {}

    async fn on_message_delete(
        &self,
        _ctx: &Context,
        _channel_id: ChannelId,
        _message_id: MessageId,
        _guild_id: Option<GuildId>,
    ) {
    }
}
