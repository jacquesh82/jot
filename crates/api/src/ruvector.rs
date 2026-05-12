use anyhow::Result;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Hit {
    pub embedding_id: String,
    pub score: f32,
}

#[async_trait::async_trait]
pub trait Ruvector: Send + Sync {
    async fn embed(&self, text: &str) -> Result<String>;
    async fn knn(&self, query: &str, top_k: usize) -> Result<Vec<Hit>>;
    async fn delete(&self, embedding_id: &str) -> Result<()>;
}

pub struct StubRuvector;

#[async_trait::async_trait]
impl Ruvector for StubRuvector {
    async fn embed(&self, text: &str) -> Result<String> {
        let mut h = Sha256::new();
        h.update(text.as_bytes());
        Ok(format!("stub-{:x}", h.finalize()))
    }
    async fn knn(&self, _query: &str, _top_k: usize) -> Result<Vec<Hit>> {
        Ok(vec![])
    }
    async fn delete(&self, _embedding_id: &str) -> Result<()> {
        Ok(())
    }
}

pub struct CliRuvector {
    pub bin: String,
}

#[async_trait::async_trait]
impl Ruvector for CliRuvector {
    async fn embed(&self, text: &str) -> Result<String> {
        let out = tokio::process::Command::new(&self.bin)
            .args(["embed", "--text", text])
            .output()
            .await?;
        if !out.status.success() {
            anyhow::bail!(
                "ruvector embed failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        #[derive(Deserialize)]
        struct R {
            embedding_id: String,
        }
        let r: R = serde_json::from_slice(&out.stdout)?;
        Ok(r.embedding_id)
    }
    async fn knn(&self, query: &str, top_k: usize) -> Result<Vec<Hit>> {
        let out = tokio::process::Command::new(&self.bin)
            .args(["knn", "--query", query, "--top-k", &top_k.to_string()])
            .output()
            .await?;
        if !out.status.success() {
            anyhow::bail!(
                "ruvector knn failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        }
        let hits: Vec<Hit> = serde_json::from_slice(&out.stdout)?;
        Ok(hits)
    }
    async fn delete(&self, embedding_id: &str) -> Result<()> {
        tokio::process::Command::new(&self.bin)
            .args(["delete", "--id", embedding_id])
            .output()
            .await?;
        Ok(())
    }
}

pub fn make_default() -> std::sync::Arc<dyn Ruvector> {
    if let Ok(bin) = std::env::var("RUVECTOR_BIN") {
        std::sync::Arc::new(CliRuvector { bin })
    } else if which::which("ruvector").is_ok() {
        std::sync::Arc::new(CliRuvector {
            bin: "ruvector".into(),
        })
    } else {
        std::sync::Arc::new(StubRuvector)
    }
}
