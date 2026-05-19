use crate::state::AppState;
use axum::{extract::State, http::StatusCode, Json};
use jot_protocol::health::*;

#[utoipa::path(
    get,
    path = "/health",
    tag = "health",
    responses(
        (status = 200, description = "Server is healthy", body = HealthResponse)
    )
)]
pub async fn health(State(state): State<AppState>) -> (StatusCode, Json<HealthResponse>) {
    (
        StatusCode::OK,
        Json(HealthResponse {
            status: "ok".to_string(),
            schema_version: state.schema_version,
        }),
    )
}
