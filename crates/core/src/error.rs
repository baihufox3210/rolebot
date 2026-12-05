use thiserror::Error;

pub type CoreResult<T> = Result<T, CoreError>;

#[derive(Debug, Error)]
pub enum CoreError {
    /// Input from a user that we refuse to act on. Safe to show as-is.
    #[error("{0}")]
    Validation(String),

    #[error("not found")]
    NotFound,

    #[error("Discord API error: {0}")]
    Discord(#[from] serenity::Error),

    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),
}

impl CoreError {
    pub fn validation(msg: impl Into<String>) -> Self {
        Self::Validation(msg.into())
    }
}
