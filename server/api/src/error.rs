use axum::{
    http::StatusCode,
    response::{IntoResponse, Response},
    Json,
};
use jot_protocol::{ApiErrorCode, ApiErrorResponse, PROTOCOL_VERSION};

#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("not found")]
    NotFound,
    #[error("unauthorized")]
    Unauthorized,
    #[error("forbidden: {0}")]
    Forbidden(String),
    #[error("bad request: {0}")]
    BadRequest(String),
    #[error("storage error: {0}")]
    Storage(#[from] storage::StorageError),
    #[error("internal error: {0}")]
    Internal(String),
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let code = match &self {
            ApiError::NotFound => ApiErrorCode::NotFound,
            ApiError::Unauthorized => ApiErrorCode::Unauthorized,
            ApiError::Forbidden(_) => ApiErrorCode::Forbidden,
            ApiError::BadRequest(_) => ApiErrorCode::BadRequest,
            ApiError::Storage(_) | ApiError::Internal(_) => ApiErrorCode::Internal,
        };
        let body = ApiErrorResponse {
            code: code.clone(),
            message: self.to_string(),
            protocol_version: PROTOCOL_VERSION.to_string(),
            details: None,
        };
        let status =
            StatusCode::from_u16(code.http_status()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        (status, Json(body)).into_response()
    }
}
