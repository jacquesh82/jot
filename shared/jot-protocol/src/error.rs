use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

/// Stable error codes returned by the jot API. Clients should switch on
/// the `code` field; the `message` is for humans and may change.
#[derive(Debug, Clone, Serialize, Deserialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ApiErrorCode {
    Unauthorized,
    Forbidden,
    NotFound,
    BadRequest,
    Conflict,
    ValidationFailed,
    RateLimited,
    Internal,
}

impl ApiErrorCode {
    pub fn http_status(self) -> u16 {
        match self {
            ApiErrorCode::Unauthorized => 401,
            ApiErrorCode::Forbidden => 403,
            ApiErrorCode::NotFound => 404,
            ApiErrorCode::BadRequest => 400,
            ApiErrorCode::Conflict => 409,
            ApiErrorCode::ValidationFailed => 422,
            ApiErrorCode::RateLimited => 429,
            ApiErrorCode::Internal => 500,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, ToSchema)]
pub struct ApiErrorResponse {
    pub code: ApiErrorCode,
    pub message: String,
    /// Wire protocol version of the server that produced this error.
    pub protocol_version: String,
    /// Optional machine-readable details (validation errors, etc.).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub details: Option<serde_json::Value>,
}
