//! The gateway side of the bot.
//!
//! Each behaviour lives in its own [`Feature`]. The [`Dispatcher`] is the only
//! serenity `EventHandler`; it forwards every event to every feature, and the
//! gateway intents are the union of what features ask for. To add a feature:
//! implement [`Feature`] in `features/`, then register it in [`build_client`].

pub mod card;
pub mod dispatcher;
pub mod feature;
pub mod features;

use std::sync::Arc;

use anyhow::Result;
use rolebot_core::repo::{MarriageRepo, ReactionRoleRepo};
use serenity::all::{Client, GatewayIntents};

pub use dispatcher::Dispatcher;
pub use feature::Feature;

/// Everything features may depend on. Extend this as features grow.
pub struct BotDeps {
    pub reaction_roles: ReactionRoleRepo,
    pub marriage: MarriageRepo,
    pub fixed_marriages: Vec<rolebot_core::models::FixedCouple>,
}

pub fn features(deps: BotDeps) -> Vec<Arc<dyn Feature>> {
    vec![
        Arc::new(features::reaction_roles::ReactionRoles::new(
            deps.reaction_roles,
        )),
        Arc::new(features::menu::Menu),
        Arc::new(features::games::Games),
        Arc::new(features::marriage::Marriage::new(
            deps.marriage,
            deps.fixed_marriages,
        )),
    ]
}

pub async fn build_client(token: &str, deps: BotDeps) -> Result<Client> {
    let features = features(deps);
    let intents = features
        .iter()
        .fold(GatewayIntents::GUILDS, |acc, f| acc | f.intents());

    for f in &features {
        tracing::info!(feature = f.name(), "feature enabled");
    }

    let client = Client::builder(token, intents)
        .event_handler(Dispatcher::new(features))
        .await?;
    Ok(client)
}
