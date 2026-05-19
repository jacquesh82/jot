use crate::{auth::AuthContext, error::McpError, ops::JotOps, scopes};
use rmcp::model::{
    AnnotateAble, RawResource, ReadResourceResult, Resource, ResourceContents,
};
use uuid::Uuid;

/// Static resource catalog served to LLM clients.
pub fn catalog() -> Vec<Resource> {
    vec![
        RawResource::new("jot://note/{id}", "note")
            .with_description("A jot note rendered as JSON metadata")
            .with_mime_type("application/json")
            .no_annotation(),
        RawResource::new("jot://board/{id}", "board")
            .with_description("A jot board with its metadata")
            .with_mime_type("application/json")
            .no_annotation(),
        RawResource::new("jot://search?q={query}", "search")
            .with_description("Search jot notes — returns suggestion hits as JSON")
            .with_mime_type("application/json")
            .no_annotation(),
    ]
}

/// Dispatch a resource read by URI.
pub async fn read<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    uri: &str,
) -> Result<ReadResourceResult, McpError> {
    if let Some(id_str) = uri.strip_prefix("jot://note/") {
        read_note(ops, ctx, uri, id_str).await
    } else if let Some(id_str) = uri.strip_prefix("jot://board/") {
        read_board(ops, ctx, uri, id_str).await
    } else if let Some(query) = uri.strip_prefix("jot://search?q=") {
        read_search(ops, ctx, uri, query).await
    } else {
        Err(McpError::NotFound(format!("unknown resource URI: {uri}")))
    }
}

async fn read_note<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    uri: &str,
    id_str: &str,
) -> Result<ReadResourceResult, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    let id = parse_uuid(id_str)?;
    let note = ops.get_note(ctx, id).await?;
    let text = serde_json::to_string_pretty(&note)
        .unwrap_or_else(|_| "{}".into());
    Ok(ReadResourceResult::new(vec![
        ResourceContents::text(uri, text).with_mime_type("application/json"),
    ]))
}

async fn read_board<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    uri: &str,
    id_str: &str,
) -> Result<ReadResourceResult, McpError> {
    if !ctx.has_scope(scopes::BOARDS_READ) {
        return Err(McpError::MissingScope(scopes::BOARDS_READ));
    }
    let id = parse_uuid(id_str)?;
    let board = ops.get_board(ctx, id).await?;
    let text = serde_json::to_string_pretty(&board)
        .unwrap_or_else(|_| "{}".into());
    Ok(ReadResourceResult::new(vec![
        ResourceContents::text(uri, text).with_mime_type("application/json"),
    ]))
}

async fn read_search<O: JotOps>(
    ops: &O,
    ctx: &AuthContext,
    uri: &str,
    query: &str,
) -> Result<ReadResourceResult, McpError> {
    if !ctx.has_scope(scopes::NOTES_READ) {
        return Err(McpError::MissingScope(scopes::NOTES_READ));
    }
    let hits = ops.search(ctx, query.to_string(), 20).await?;
    let text = serde_json::to_string_pretty(&hits)
        .unwrap_or_else(|_| "[]".into());
    Ok(ReadResourceResult::new(vec![
        ResourceContents::text(uri, text).with_mime_type("application/json"),
    ]))
}

fn parse_uuid(s: &str) -> Result<Uuid, McpError> {
    s.parse::<Uuid>()
        .map_err(|_| McpError::InvalidArgument(format!("invalid UUID: {s}")))
}
