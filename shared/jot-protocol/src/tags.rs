//! `tags` domain wire types.

use serde::{Deserialize, Serialize};
use utoipa::ToSchema;

#[derive(Serialize, ToSchema)]
pub struct TagDto {
    pub name: String,
    pub color: Option<String>,
}

#[derive(Deserialize, ToSchema)]
pub struct PutTagBody {
    pub color: Option<String>,
}
