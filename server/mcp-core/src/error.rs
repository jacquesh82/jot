use thiserror::Error;

#[derive(Debug, Error)]
pub enum McpError {
    #[error("unauthorized: {0}")]
    Unauthorized(&'static str),
    #[error("missing scope: {0}")]
    MissingScope(&'static str),
    #[error("not found: {0}")]
    NotFound(String),
    #[error("invalid argument: {0}")]
    InvalidArgument(String),
    #[error(transparent)]
    Backend(#[from] anyhow::Error),
}
