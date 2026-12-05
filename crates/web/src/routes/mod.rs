mod assets;
mod auth;
mod guilds;
mod panels;

use axum::routing::{delete, get, post};
use axum::Router;

use crate::state::AppState;

pub fn router(state: AppState) -> Router {
    let api = Router::new()
        .route("/me", get(auth::me))
        .route("/guilds", get(guilds::list))
        .route("/guilds/{guild_id}", get(guilds::detail))
        .route(
            "/guilds/{guild_id}/panels",
            get(panels::list).post(panels::create),
        )
        .route(
            "/guilds/{guild_id}/panels/{panel_id}",
            delete(panels::remove),
        );

    Router::new()
        .route("/", get(assets::index))
        .route("/assets/app.css", get(assets::css))
        .route("/assets/app.js", get(assets::js))
        .route("/auth/login", get(auth::login))
        .route("/auth/callback", get(auth::callback))
        .route("/auth/logout", post(auth::logout))
        .nest("/api", api)
        .with_state(state)
}
