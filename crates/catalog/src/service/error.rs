use common::code::ApiCode;
use sea_orm::DbErr;
use thiserror::Error;

use crate::store::error::StoreError;

#[derive(Debug, Error)]
pub enum ServiceError {
    #[error("[InvalidParams] {0}")]
    InvalidParams(String),

    #[error("[Conflict] {0}")]
    Conflict(String),

    #[error("[StateChanged] {0}")]
    StateChanged(String),

    #[error("[Technical] {0}")]
    Database(#[from] DbErr),

    #[error("[Technical] {0}")]
    Internal(String),
}

impl ServiceError {
    pub fn code(&self) -> ApiCode {
        match self {
            Self::InvalidParams(_) => ApiCode::InvalidParams,
            Self::Conflict(_) => ApiCode::Conflict,
            Self::StateChanged(_) => ApiCode::StateChanged,
            Self::Database(_) | Self::Internal(_) => ApiCode::Internal,
        }
    }

    pub fn public_message(&self) -> &str {
        match self {
            Self::InvalidParams(msg) | Self::Conflict(msg) | Self::StateChanged(msg) => msg,
            Self::Database(_) | Self::Internal(_) => "服务暂时不可用",
        }
    }
}

impl From<StoreError> for ServiceError {
    fn from(value: StoreError) -> Self {
        match value {
            StoreError::Technical(e) => Self::Database(e),
        }
    }
}
