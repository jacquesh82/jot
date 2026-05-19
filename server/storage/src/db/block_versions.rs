use crate::db::Db;
use crate::StorageError;
use chrono::{DateTime, Utc};
use jot_core::models::BlockType;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BlockVersion {
    pub id: Uuid,
    pub block_id: Uuid,
    pub block_type: BlockType,
    pub content: Vec<u8>,
    pub metadata: Option<Vec<u8>>,
    pub created_at: DateTime<Utc>,
}

impl Db {
    pub async fn insert_block_version(&self, v: &BlockVersion) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO block_versions (id, block_id, block_type, content, metadata, created_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(v.id.to_string())
        .bind(v.block_id.to_string())
        .bind(v.block_type.as_str())
        .bind(&v.content)
        .bind(v.metadata.as_deref())
        .bind(v.created_at.to_rfc3339())
        .execute(&self.0)
        .await?;
        Ok(())
    }

    pub async fn list_block_versions(
        &self,
        block_id: Uuid,
    ) -> Result<Vec<BlockVersion>, StorageError> {
        let rows = sqlx::query(
            "SELECT * FROM block_versions WHERE block_id = ? ORDER BY created_at DESC LIMIT 200",
        )
        .bind(block_id.to_string())
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let id: String = r.get("id");
                let block_id_s: String = r.get("block_id");
                let bt: String = r.get("block_type");
                let created: String = r.get("created_at");
                BlockVersion {
                    id: Uuid::parse_str(&id).unwrap(),
                    block_id: Uuid::parse_str(&block_id_s).unwrap(),
                    block_type: BlockType::from_str(&bt),
                    content: r.get("content"),
                    metadata: r.get("metadata"),
                    created_at: DateTime::parse_from_rfc3339(&created)
                        .unwrap()
                        .with_timezone(&Utc),
                }
            })
            .collect())
    }

    pub async fn get_block_version(&self, id: Uuid) -> Result<Option<BlockVersion>, StorageError> {
        let row = sqlx::query("SELECT * FROM block_versions WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.0)
            .await?;
        Ok(row.map(|r| {
            let id_s: String = r.get("id");
            let block_id_s: String = r.get("block_id");
            let bt: String = r.get("block_type");
            let created: String = r.get("created_at");
            BlockVersion {
                id: Uuid::parse_str(&id_s).unwrap(),
                block_id: Uuid::parse_str(&block_id_s).unwrap(),
                block_type: BlockType::from_str(&bt),
                content: r.get("content"),
                metadata: r.get("metadata"),
                created_at: DateTime::parse_from_rfc3339(&created)
                    .unwrap()
                    .with_timezone(&Utc),
            }
        }))
    }

    pub async fn last_block_version_at(
        &self,
        block_id: Uuid,
    ) -> Result<Option<DateTime<Utc>>, StorageError> {
        let row = sqlx::query(
            "SELECT created_at FROM block_versions WHERE block_id = ? ORDER BY created_at DESC LIMIT 1",
        )
        .bind(block_id.to_string())
        .fetch_optional(&self.0)
        .await?;
        Ok(row.map(|r| {
            let s: String = r.get("created_at");
            DateTime::parse_from_rfc3339(&s)
                .unwrap()
                .with_timezone(&Utc)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    async fn seed_block(db: &Db) -> Uuid {
        let board = Uuid::new_v4();
        let note = Uuid::new_v4();
        let block = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO boards (id, identity_id, name, position, created_at) VALUES (?,?,?,?,?)",
        )
        .bind(board.to_string())
        .bind(Uuid::new_v4().to_string())
        .bind("b")
        .bind(0i32)
        .bind(Utc::now().to_rfc3339())
        .execute(&db.0)
        .await
        .unwrap();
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
            .execute(&db.0).await.unwrap();
        sqlx::query("INSERT INTO blocks (id, note_id, position, block_type, content, created_at, updated_at) VALUES (?,?,?,?,?,?,?)")
            .bind(block.to_string())
            .bind(note.to_string())
            .bind(1.0f64)
            .bind("text")
            .bind(b"hello".to_vec())
            .bind(Utc::now().to_rfc3339())
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0).await.unwrap();
        block
    }

    #[tokio::test]
    async fn insert_and_list_versions() {
        let db = test_db().await;
        let block = seed_block(&db).await;
        let v = BlockVersion {
            id: Uuid::new_v4(),
            block_id: block,
            block_type: BlockType::Text,
            content: b"old content".to_vec(),
            metadata: None,
            created_at: Utc::now(),
        };
        db.insert_block_version(&v).await.unwrap();
        let listed = db.list_block_versions(block).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].content, b"old content");
        let got = db.get_block_version(v.id).await.unwrap().unwrap();
        assert_eq!(got.id, v.id);
        assert!(db.last_block_version_at(block).await.unwrap().is_some());
    }
}
