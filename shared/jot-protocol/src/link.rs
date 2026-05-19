//! `link` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct InitLinkResponse {
    pub token: String,
    /// 4-digit PIN code to display to the user
    pub code: String,
    pub expires_at: String,
}

#[derive(Serialize, ToSchema)]
pub struct LinkInfoResponse {
    pub token: String,
    pub code: String,
    /// "pending" | "confirmed" | "expired"
    pub status: String,
    pub expires_at: String,
}

#[derive(Serialize, ToSchema)]
pub struct LinkStatusResponse {
    /// "pending" | "confirmed" | "expired"
    pub status: String,
    /// JWT for the new device, present only when status = "confirmed"
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jwt: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct ConfirmLinkBody {
    pub token: String,
    pub device_name: Option<String>,
}
