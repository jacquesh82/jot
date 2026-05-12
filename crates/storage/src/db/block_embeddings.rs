use crate::db::Db;
use crate::StorageError;
use chrono::Utc;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BlockEmbedding {
    pub block_id: Uuid,
    pub embedding_id: String,
    pub text_hash: String,
    pub updated_at: chrono::DateTime<chrono::Utc>,
}

impl Db {
    pub async fn upsert_block_embedding(
        &self,
        block_id: Uuid,
        embedding_id: &str,
        text_hash: &str,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO block_embeddings (block_id, embedding_id, text_hash, updated_at)
             VALUES (?, ?, ?, ?)
             ON CONFLICT(block_id) DO UPDATE SET
               embedding_id = excluded.embedding_id,
               text_hash = excluded.text_hash,
               updated_at = excluded.updated_at",
        )
        .bind(block_id.to_string())
        .bind(embedding_id)
        .bind(text_hash)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.0)
        .await?;
        Ok(())
    }

    pub async fn get_block_embedding(
        &self,
        block_id: Uuid,
    ) -> Result<Option<BlockEmbedding>, StorageError> {
        let row = sqlx::query("SELECT * FROM block_embeddings WHERE block_id = ?")
            .bind(block_id.to_string())
            .fetch_optional(&self.0)
            .await?;
        Ok(row.map(|r| BlockEmbedding {
            block_id,
            embedding_id: r.get("embedding_id"),
            text_hash: r.get("text_hash"),
            updated_at: chrono::DateTime::parse_from_rfc3339(&r.get::<String, _>("updated_at"))
                .unwrap()
                .with_timezone(&Utc),
        }))
    }

    pub async fn delete_block_embedding(&self, block_id: Uuid) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM block_embeddings WHERE block_id = ?")
            .bind(block_id.to_string())
            .execute(&self.0)
            .await?;
        Ok(())
    }

    /// Returns the block_id stored against the given ruvector embedding id.
    pub async fn block_id_for_embedding(
        &self,
        embedding_id: &str,
    ) -> Result<Option<Uuid>, StorageError> {
        let row = sqlx::query("SELECT block_id FROM block_embeddings WHERE embedding_id = ?")
            .bind(embedding_id)
            .fetch_optional(&self.0)
            .await?;
        Ok(row.map(|r| Uuid::parse_str(&r.get::<String, _>("block_id")).unwrap()))
    }

    /// (indexed, total_text_blocks_eligible)
    pub async fn embedding_progress(
        &self,
        identity_id: Uuid,
    ) -> Result<(i64, i64), StorageError> {
        let row = sqlx::query(
            "SELECT
               (SELECT COUNT(*) FROM block_embeddings be
                  JOIN blocks bk ON bk.id = be.block_id
                  JOIN notes  n  ON n.id  = bk.note_id
                  JOIN boards b  ON b.id  = n.board_id
                 WHERE b.identity_id = ?) AS indexed,
               (SELECT COUNT(*) FROM blocks bk
                  JOIN notes  n  ON n.id  = bk.note_id
                  JOIN boards b  ON b.id  = n.board_id
                 WHERE b.identity_id = ? AND bk.block_type = 'text' AND LENGTH(bk.content) >= 30) AS total",
        )
        .bind(identity_id.to_string())
        .bind(identity_id.to_string())
        .fetch_one(&self.0)
        .await?;
        Ok((row.get::<i64, _>("indexed"), row.get::<i64, _>("total")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    #[tokio::test]
    async fn upsert_then_get() {
        let db = test_db().await;
        let identity = Uuid::new_v4();
        sqlx::query("INSERT INTO identities (id, friendly_name, created_at) VALUES (?, ?, ?)")
            .bind(identity.to_string())
            .bind(format!("ident-{}", identity))
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();
        let board = Uuid::new_v4();
        sqlx::query("INSERT INTO boards (id, identity_id, name, position, created_at) VALUES (?,?,?,?,?)")
            .bind(board.to_string())
            .bind(identity.to_string())
            .bind("b")
            .bind(0i32)
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();
        let note = Uuid::new_v4();
        sqlx::query("INSERT INTO notes (id, note_type, content, color, board_id, position, blob_key, size, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?)")
            .bind(note.to_string())
            .bind("text")
            .bind(b"".to_vec())
            .bind("#FFF")
            .bind(board.to_string())
            .bind(0i32)
            .bind(Uuid::new_v4().to_string())
            .bind(0i64)
            .bind(Utc::now().to_rfc3339())
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();
        let block = Uuid::new_v4();
        sqlx::query("INSERT INTO blocks (id, note_id, position, block_type, content, created_at, updated_at) VALUES (?,?,?,?,?,?,?)")
            .bind(block.to_string())
            .bind(note.to_string())
            .bind(1.0f64)
            .bind("text")
            .bind(vec![0u8; 30])
            .bind(Utc::now().to_rfc3339())
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();

        db.upsert_block_embedding(block, "ruv-1", "hash1")
            .await
            .unwrap();
        let got = db.get_block_embedding(block).await.unwrap().unwrap();
        assert_eq!(got.embedding_id, "ruv-1");

        db.upsert_block_embedding(block, "ruv-2", "hash2")
            .await
            .unwrap();
        let got2 = db.get_block_embedding(block).await.unwrap().unwrap();
        assert_eq!(got2.embedding_id, "ruv-2");
        assert_eq!(got2.text_hash, "hash2");

        let (indexed, total) = db.embedding_progress(identity).await.unwrap();
        assert_eq!(indexed, 1);
        assert_eq!(total, 1);

        assert_eq!(
            db.block_id_for_embedding("ruv-2").await.unwrap(),
            Some(block)
        );
    }

    #[tokio::test]
    async fn embeddings_enabled_round_trip() {
        let db = test_db().await;
        let identity = Uuid::new_v4();
        sqlx::query("INSERT INTO identities (id, friendly_name, created_at) VALUES (?, ?, ?)")
            .bind(identity.to_string())
            .bind(format!("ident-{}", identity))
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();
        assert!(!db.embeddings_enabled(identity).await.unwrap());
        db.set_embeddings_enabled(identity, true).await.unwrap();
        assert!(db.embeddings_enabled(identity).await.unwrap());
    }
}
