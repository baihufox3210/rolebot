use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::Json;
use rolebot_core::CoreError;
use serde_json::json;

pub type ApiResult<T> = Result<T, ApiError>;

/// Every API failure becomes `{ "error": "<message>" }` with a fitting status.
/// Messages are written for the dashboard user, in Traditional Chinese.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("請先登入。")]
    Unauthorized,
    #[error("{0}")]
    Forbidden(String),
    #[error("找不到這個項目。")]
    NotFound,
    #[error("{0}")]
    BadRequest(String),
    #[error("{0}")]
    Conflict(String),
    #[error("{0}")]
    Upstream(String),
    #[error("伺服器發生錯誤，請稍後再試。")]
    Internal(#[from] anyhow::Error),
}

impl ApiError {
    pub fn forbidden(msg: impl Into<String>) -> Self {
        Self::Forbidden(msg.into())
    }
    pub fn bad_request(msg: impl Into<String>) -> Self {
        Self::BadRequest(msg.into())
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match &self {
            Self::Unauthorized => StatusCode::UNAUTHORIZED,
            Self::Forbidden(_) => StatusCode::FORBIDDEN,
            Self::NotFound => StatusCode::NOT_FOUND,
            Self::BadRequest(_) => StatusCode::BAD_REQUEST,
            Self::Conflict(_) => StatusCode::CONFLICT,
            Self::Upstream(_) => StatusCode::BAD_GATEWAY,
            Self::Internal(err) => {
                tracing::error!(error = ?err, "internal error");
                StatusCode::INTERNAL_SERVER_ERROR
            }
        };
        (status, Json(json!({ "error": self.to_string() }))).into_response()
    }
}

impl From<CoreError> for ApiError {
    fn from(err: CoreError) -> Self {
        match err {
            CoreError::Validation(msg) => Self::BadRequest(msg),
            CoreError::NotFound => Self::NotFound,
            CoreError::Discord(e) => e.into(),
            CoreError::Database(e) => Self::Internal(e.into()),
        }
    }
}

impl From<serenity::Error> for ApiError {
    fn from(err: serenity::Error) -> Self {
        tracing::warn!(%err, "Discord API call failed");
        Self::Upstream(format!("Discord 拒絕了這個請求：{err}"))
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(err: reqwest::Error) -> Self {
        if err.status() == Some(reqwest::StatusCode::UNAUTHORIZED) {
            return Self::Unauthorized;
        }
        tracing::warn!(%err, "Discord OAuth call failed");
        Self::Upstream("無法連線到 Discord，請稍後再試。".into())
    }
}
