use crate::auth::middleware::AuthenticatedDevice;
use crate::state::AppState;
use crate::ApiError;
use axum::{
    extract::{Query, State},
    Json,
};
use serde::{Deserialize, Serialize};
use storage::db::shares::permission_allows;
use utoipa::ToSchema;
use uuid::Uuid;

#[derive(Deserialize)]
pub struct RelatedQuery {
    pub note_id: Option<Uuid>,
    pub tag: Option<String>,
    pub top_k: Option<usize>,
}

#[derive(Serialize, ToSchema)]
pub struct SuggestionHit {
    pub block_id: String,
    pub source_note_id: String,
    pub score: f32,
    pub snippet_b64: String,
}

pub async fn related(
    State(state): State<AppState>,
    auth: AuthenticatedDevice,
    Query(q): Query<RelatedQuery>,
) -> Result<Json<Vec<SuggestionHit>>, ApiError> {
    let identity = Uuid::parse_str(&auth.0.identity_id)
        .map_err(|_| ApiError::BadRequest("bad identity".into()))?;
    if !state.db.embeddings_enabled(identity).await? {
        return Ok(Json(vec![]));
    }

    let query_text = match (&q.note_id, &q.tag) {
        (Some(_), _) => String::new(),
        (_, Some(t)) => t.clone(),
        _ => return Err(ApiError::BadRequest("note_id or tag required".into())),
    };
    if query_text.is_empty() {
        return Ok(Json(vec![]));
    }

    let top_k = q.top_k.unwrap_or(5);
    let hits = state
        .ruvector
        .knn(&query_text, top_k.saturating_mul(3))
        .await
        .map_err(|e| ApiError::Internal(format!("ruvector: {e}")))?;

    let mut out: Vec<SuggestionHit> = Vec::new();
    for h in hits {
        if let Some(b_id) = state.db.block_id_for_embedding(&h.embedding_id).await? {
            if let Some(b) = state.db.get_block(b_id).await? {
                let perm = state
                    .db
                    .note_permission_for(b.note_id.to_string().as_str(), &auth.0.identity_id)
                    .await?;
                if permission_allows(&perm, "read") {
                    use base64::Engine;
                    let snippet = base64::engine::general_purpose::STANDARD.encode(&b.content);
                    out.push(SuggestionHit {
                        block_id: b_id.to_string(),
                        source_note_id: b.note_id.to_string(),
                        score: h.score,
                        snippet_b64: snippet,
                    });
                    if out.len() >= top_k {
                        break;
                    }
                }
            }
        }
    }
    Ok(Json(out))
}
