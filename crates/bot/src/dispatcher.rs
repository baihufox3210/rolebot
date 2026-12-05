use std::sync::Arc;

use serenity::all::{
    ChannelId, Command, Context, CreateCommand, EventHandler, GuildId, Interaction, Message,
    MessageId, Reaction, Ready,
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

        // Global commands are replaced as a set, so every feature's commands go out together.
        let commands: Vec<CreateCommand> =
            self.features.iter().flat_map(|f| f.commands()).collect();
        if !commands.is_empty() {
            match Command::set_global_commands(&ctx.http, commands).await {
                Ok(registered) => {
                    tracing::info!(count = registered.len(), "slash commands registered")
                }
                Err(err) => tracing::error!(%err, "failed to register slash commands"),
            }
        }

        for f in &self.features {
            f.on_ready(&ctx, &ready).await;
        }
    }

    async fn message(&self, ctx: Context, message: Message) {
        for f in &self.features {
            f.on_message(&ctx, &message).await;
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
        match interaction {
            Interaction::Component(component) => {
                for f in &self.features {
                    f.on_component(&ctx, &component).await;
                }
            }
            Interaction::Command(command) => {
                for f in &self.features {
                    f.on_command(&ctx, &command).await;
                }
            }
            _ => {}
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
