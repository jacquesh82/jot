use crate::db::Db;
use crate::StorageError;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BlockPermission {
    pub id: Uuid,
    pub block_id: Uuid,
    pub identity_id: Uuid,
    pub permission: String,
    pub created_at: DateTime<Utc>,
}

impl Db {
    pub async fn upsert_block_permission(
        &self,
        block_id: Uuid,
        identity_id: Uuid,
        permission: &str,
    ) -> Result<(), StorageError> {
        if !matches!(permission, "read" | "write" | "delete") {
            return Err(StorageError::Database(sqlx::Error::Protocol(
                "bad permission".into(),
            )));
        }
        sqlx::query(
            "INSERT INTO block_permissions (id, block_id, identity_id, permission, created_at) \
             VALUES (?, ?, ?, ?, ?) \
             ON CONFLICT(block_id, identity_id) DO UPDATE SET permission = excluded.permission",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(block_id.to_string())
        .bind(identity_id.to_string())
        .bind(permission)
        .bind(Utc::now().to_rfc3339())
        .execute(&self.0)
        .await?;
        Ok(())
    }

    pub async fn list_block_permissions(
        &self,
        block_id: Uuid,
    ) -> Result<Vec<BlockPermission>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, block_id, identity_id, permission, created_at \
             FROM block_permissions WHERE block_id = ? ORDER BY created_at ASC",
        )
        .bind(block_id.to_string())
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let id: String = r.get("id");
                let bid: String = r.get("block_id");
                let iid: String = r.get("identity_id");
                let created: String = r.get("created_at");
                BlockPermission {
                    id: Uuid::parse_str(&id).unwrap_or_else(|_| Uuid::nil()),
                    block_id: Uuid::parse_str(&bid).unwrap_or_else(|_| Uuid::nil()),
                    identity_id: Uuid::parse_str(&iid).unwrap_or_else(|_| Uuid::nil()),
                    permission: r.get("permission"),
                    created_at: DateTime::parse_from_rfc3339(&created)
                        .map(|d| d.with_timezone(&Utc))
                        .unwrap_or_else(|_| Utc::now()),
                }
            })
            .collect())
    }

    pub async fn block_permission_for(
        &self,
        block_id: Uuid,
        identity_id: &str,
    ) -> Result<Option<String>, StorageError> {
        let row = sqlx::query(
            "SELECT permission FROM block_permissions WHERE block_id = ? AND identity_id = ?",
        )
        .bind(block_id.to_string())
        .bind(identity_id)
        .fetch_optional(&self.0)
        .await?;
        Ok(row.map(|r| r.get::<String, _>("permission")))
    }

    pub async fn has_any_block_permissions(&self, block_id: Uuid) -> Result<bool, StorageError> {
        let row = sqlx::query("SELECT 1 FROM block_permissions WHERE block_id = ? LIMIT 1")
            .bind(block_id.to_string())
            .fetch_optional(&self.0)
            .await?;
        Ok(row.is_some())
    }

    pub async fn delete_block_permission(
        &self,
        block_id: Uuid,
        identity_id: Uuid,
    ) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM block_permissions WHERE block_id = ? AND identity_id = ?")
            .bind(block_id.to_string())
            .bind(identity_id.to_string())
            .execute(&self.0)
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;
    use chrono::Utc;
    use jot_core::models::{Block, BlockType};

    async fn make_block(db: &Db) -> Uuid {
        // Insert a board + note + block so all FKs are satisfied.
        let board = Uuid::new_v4();
        let note_id = Uuid::new_v4();
        let now = Utc::now();
        sqlx::query(
            "INSERT INTO boards (id, identity_id, name, position, created_at) VALUES (?,?,?,?,?)",
        )
        .bind(board.to_string())
        .bind(Uuid::new_v4().to_string())
        .bind("b")
        .bind(0i32)
        .bind(now.to_rfc3339())
        .execute(&db.0)
        .await
        .unwrap();
        sqlx::query("INSERT INTO notes (id, note_type, content, color, board_id, position, blob_key, size, created_at, updated_at) VALUES (?,?,?,?,?,?,?,?,?,?)")
            .bind(note_id.to_string())
            .bind("text")
            .bind(b"".to_vec())
            .bind("#FFF")
            .bind(board.to_string())
            .bind(0i32)
            .bind(Uuid::new_v4().to_string())
            .bind(0i64)
            .bind(now.to_rfc3339())
            .bind(now.to_rfc3339())
            .execute(&db.0).await.unwrap();
        let block_id = Uuid::new_v4();
        let b = Block {
            id: block_id,
            note_id,
            parent_block_id: None,
            position: 1.0,
            block_type: BlockType::Text,
            content: b"hello".to_vec(),
            metadata: None,
            collapsed: false,
            created_at: now,
            updated_at: now,
        };
        db.insert_block(&b).await.unwrap();
        block_id
    }

    #[tokio::test]
    async fn upsert_list_lookup_delete() {
        let db = test_db().await;
        let block_id = make_block(&db).await;
        let alice = Uuid::new_v4();
        let bob = Uuid::new_v4();

        assert!(!db.has_any_block_permissions(block_id).await.unwrap());

        db.upsert_block_permission(block_id, alice, "read")
            .await
            .unwrap();
        db.upsert_block_permission(block_id, bob, "write")
            .await
            .unwrap();

        let listed = db.list_block_permissions(block_id).await.unwrap();
        assert_eq!(listed.len(), 2);

        assert!(db.has_any_block_permissions(block_id).await.unwrap());
        let p = db
            .block_permission_for(block_id, &alice.to_string())
            .await
            .unwrap();
        assert_eq!(p.as_deref(), Some("read"));

        // upsert overrides
        db.upsert_block_permission(block_id, alice, "delete")
            .await
            .unwrap();
        let p = db
            .block_permission_for(block_id, &alice.to_string())
            .await
            .unwrap();
        assert_eq!(p.as_deref(), Some("delete"));

        db.delete_block_permission(block_id, alice).await.unwrap();
        let p = db
            .block_permission_for(block_id, &alice.to_string())
            .await
            .unwrap();
        assert!(p.is_none());

        // bad permission rejected
        let bad = db.upsert_block_permission(block_id, bob, "bogus").await;
        assert!(bad.is_err());
    }
}
