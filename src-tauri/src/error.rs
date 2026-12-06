use serde::{Serialize, Serializer};

/// Errors shown to the user. Messages are in Persian because they reach the UI as-is.
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("خطای پایگاه داده: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("یافت نشد")]
    NotFound,
}

impl AppError {
    pub fn invalid(msg: impl Into<String>) -> Self {
        AppError::Invalid(msg.into())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
