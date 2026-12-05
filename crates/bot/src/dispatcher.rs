use std::sync::Arc;

use serenity::all::{
    ChannelId, Context, EventHandler, GuildId, Interaction, MessageId, Reaction, Ready,
};
use serenity::async_trait;

use crate::Feature;

/// Fans every gateway event out to all registered features.
pub struct Dispatcher {
    features: Vec<Arc<dyn Feature>>,
}

impl Dispatcher {
    pub fn new(features: Vec<Arc<dyn Feature>>) -> Self {
        Self { features }
    }
}

#[async_trait]
impl EventHandler for Dispatcher {
    async fn ready(&self, ctx: Context, ready: Ready) {
        tracing::info!(user = %ready.user.name, guilds = ready.guilds.len(), "bot connected");

        for f in &self.features {
            f.on_ready(&ctx, &ready).await;
        }
    }

    async fn reaction_add(&self, ctx: Context, reaction: Reaction) {
        for f in &self.features {
            f.on_reaction_add(&ctx, &reaction).await;
        }
    }

    async fn reaction_remove(&self, ctx: Context, reaction: Reaction) {
        for f in &self.features {
            f.on_reaction_remove(&ctx, &reaction).await;
        }
    }

    async fn interaction_create(&self, ctx: Context, interaction: Interaction) {
        if let Interaction::Component(component) = interaction {
            for f in &self.features {
                f.on_component(&ctx, &component).await;
            }
        }
    }

    async fn message_delete(
        &self,
        ctx: Context,
        channel_id: ChannelId,
        message_id: MessageId,
        guild_id: Option<GuildId>,
    ) {
        for f in &self.features {
            f.on_message_delete(&ctx, channel_id, message_id, guild_id)
                .await;
        }
    }
}
