use serenity::all::{
    ChannelId, ComponentInteraction, Context, GatewayIntents, GuildId, MessageId, Reaction, Ready,
};
use serenity::async_trait;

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

    async fn on_message_delete(
        &self,
        _ctx: &Context,
        _channel_id: ChannelId,
        _message_id: MessageId,
        _guild_id: Option<GuildId>,
    ) {
    }
}
