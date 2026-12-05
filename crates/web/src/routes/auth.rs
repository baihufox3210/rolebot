use axum::extract::{Query, State};
use axum::response::{IntoResponse, Redirect, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use tower_sessions::Session;

use crate::auth::{CurrentUser, SessionData, SessionUser};
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

pub async fn login(State(state): State<AppState>, session: Session) -> ApiResult<Redirect> {
    let csrf = uuid::Uuid::new_v4().to_string();
    SessionData::set_oauth_state(&session, &csrf).await?;
    Ok(Redirect::to(&state.oauth.authorize_url(&csrf)))
}

#[derive(Deserialize)]
pub struct CallbackQuery {
    code: Option<String>,
    state: Option<String>,
    error: Option<String>,
}

pub async fn callback(
    State(state): State<AppState>,
    session: Session,
    Query(q): Query<CallbackQuery>,
) -> Response {
    match finish_login(&state, &session, q).await {
        Ok(()) => Redirect::to("/").into_response(),
        Err(err) => {
            tracing::warn!(%err, "login failed");
            Redirect::to("/?login=failed").into_response()
        }
    }
}

async fn finish_login(state: &AppState, session: &Session, q: CallbackQuery) -> ApiResult<()> {
    if q.error.is_some() {
        return Err(ApiError::Unauthorized);
    }
    let expected = SessionData::take_oauth_state(session).await?;
    if expected.is_none() || expected != q.state {
        return Err(ApiError::forbidden("OAuth state mismatch"));
    }
    let code = q
        .code
        .ok_or_else(|| ApiError::bad_request("missing code"))?;

    let token = state.oauth.exchange_code(&code).await?;
    let user = state.oauth.current_user(&token.access_token).await?;

    SessionData::log_in(
        session,
        SessionUser {
            id: user.id,
            username: user.username,
            global_name: user.global_name,
            avatar: user.avatar,
            access_token: token.access_token,
            refresh_token: token.refresh_token,
            expires_at: crate::auth::now_secs() + token.expires_in,
        },
    )
    .await
}

pub async fn logout(session: Session) -> ApiResult<Redirect> {
    SessionData::log_out(&session).await?;
    Ok(Redirect::to("/"))
}

#[derive(Serialize)]
pub struct Me {
    id: String,
    name: String,
    avatar_url: String,
}

pub async fn me(current: CurrentUser) -> Json<Me> {
    let u = &current.user;
    let avatar_url = match &u.avatar {
        Some(hash) => format!(
            "https://cdn.discordapp.com/avatars/{}/{}.png?size=64",
            u.id, hash
        ),
        None => {
            let index = u.id.parse::<u64>().map(|id| (id >> 22) % 6).unwrap_or(0);
            format!("https://cdn.discordapp.com/embed/avatars/{index}.png")
        }
    };
    Json(Me {
        id: u.id.clone(),
        name: u.global_name.clone().unwrap_or_else(|| u.username.clone()),
        avatar_url,
    })
}
