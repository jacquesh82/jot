use auth::jwt::JwtIssuer;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use storage::{BlobStore, Db};
use tokio::sync::broadcast;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum WsEvent {
    NoteUpdated {
        id: String,
    },
    NoteDeleted {
        id: String,
    },
    BoardUpdated {
        id: String,
    },
    BlockCreated {
        note_id: String,
        block_id: String,
    },
    BlockUpdated {
        note_id: String,
        block_id: String,
    },
    BlockMoved {
        note_id: String,
        block_id: String,
    },
    BlockDeleted {
        note_id: String,
        block_id: String,
    },
    PageResolved {
        title: String,
        note_id: String,
    },
    EmbeddingIndexed {
        block_id: String,
        indexed: i64,
        total: i64,
    },
}

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Db>,
    pub blobs: Arc<dyn BlobStore>,
    pub signing_key_pem: String,
    pub verifying_key_pem: String,
    pub ws_tx: broadcast::Sender<WsEvent>,
    pub open_registration: bool,
    pub schema_version: i64,
    /// Raw 32-byte X25519 identity private key — served to the SPA so CLI and web share the same key pair.
    pub identity_privkey: [u8; 32],
    pub ruvector: Arc<dyn crate::ruvector::Ruvector>,
    /// OAuth JWT issuer/validator (separate key from the device-JWT signing key).
    pub oauth_jwt: Option<Arc<JwtIssuer>>,
    /// Public base URL of this server instance (used in OAuth metadata).
    pub public_url: String,
    /// When true, the Bearer layer also accepts legacy device JWTs (Phase C5
    /// migration flag). Default false — new deployments only accept OAuth tokens.
    pub legacy_device_tokens: bool,
}

impl AppState {
    pub fn new(
        db: Db,
        blobs: Arc<dyn BlobStore>,
        signing_key_pem: String,
        verifying_key_pem: String,
        identity_privkey: [u8; 32],
    ) -> Self {
        let (ws_tx, _) = broadcast::channel(128);
        Self {
            db: Arc::new(db),
            blobs,
            signing_key_pem,
            verifying_key_pem,
            ws_tx,
            open_registration: false,
            schema_version: 0,
            identity_privkey,
            ruvector: crate::ruvector::make_default(),
            oauth_jwt: None,
            public_url: "http://127.0.0.1:3000".to_string(),
            legacy_device_tokens: false,
        }
    }

    pub fn with_oauth_jwt(mut self, issuer: JwtIssuer) -> Self {
        self.oauth_jwt = Some(Arc::new(issuer));
        self
    }

    pub fn with_public_url(mut self, url: String) -> Self {
        self.public_url = url;
        self
    }

    pub fn with_open_registration(mut self, enabled: bool) -> Self {
        self.open_registration = enabled;
        self
    }

    pub fn with_schema_version(mut self, version: i64) -> Self {
        self.schema_version = version;
        self
    }

    pub fn with_legacy_device_tokens(mut self, enabled: bool) -> Self {
        self.legacy_device_tokens = enabled;
        self
    }
}
