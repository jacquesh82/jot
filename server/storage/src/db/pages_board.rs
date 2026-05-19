use crate::db::Db;
use crate::StorageError;
use chrono::Utc;
use jot_core::models::Board;
use sqlx::Row;
use uuid::Uuid;

impl Db {
    /// Returns the user's "Pages" board, creating it if none exists.
    pub async fn find_or_create_pages_board(
        &self,
        identity_id: Uuid,
    ) -> Result<Board, StorageError> {
        if let Some(row) = sqlx::query(
            "SELECT id, identity_id, name, position, created_at
             FROM boards WHERE identity_id = ? AND board_kind = 'pages' LIMIT 1",
        )
        .bind(identity_id.to_string())
        .fetch_optional(&self.0)
        .await?
        {
            let id: String = row.get("id");
            let identity_id_str: String = row.get("identity_id");
            let name: String = row.get("name");
            let position: i32 = row.get("position");
            let created_at: String = row.get("created_at");
            return Ok(Board {
                id: Uuid::parse_str(&id).unwrap(),
                identity_id: Uuid::parse_str(&identity_id_str).unwrap(),
                name,
                position,
                created_at: chrono::DateTime::parse_from_rfc3339(&created_at)
                    .unwrap()
                    .with_timezone(&Utc),
            });
        }
        let board = Board {
            id: Uuid::new_v4(),
            identity_id,
            name: "Pages".to_string(),
            position: -1,
            created_at: Utc::now(),
        };
        sqlx::query(
            "INSERT INTO boards (id, identity_id, name, position, created_at, board_kind)
             VALUES (?, ?, ?, ?, ?, 'pages')",
        )
        .bind(board.id.to_string())
        .bind(board.identity_id.to_string())
        .bind(&board.name)
        .bind(board.position)
        .bind(board.created_at.to_rfc3339())
        .execute(&self.0)
        .await?;
        Ok(board)
    }

    /// Returns the user's "Journal" board, creating it if none exists.
    pub async fn find_or_create_journal_board(
        &self,
        identity_id: Uuid,
    ) -> Result<Board, StorageError> {
        if let Some(row) = sqlx::query(
            "SELECT id, identity_id, name, position, created_at
             FROM boards WHERE identity_id = ? AND board_kind = 'journal' LIMIT 1",
        )
        .bind(identity_id.to_string())
        .fetch_optional(&self.0)
        .await?
        {
            let id: String = row.get("id");
            let identity_id_str: String = row.get("identity_id");
            let name: String = row.get("name");
            let position: i32 = row.get("position");
            let created_at: String = row.get("created_at");
            return Ok(Board {
                id: Uuid::parse_str(&id).unwrap(),
                identity_id: Uuid::parse_str(&identity_id_str).unwrap(),
                name,
                position,
                created_at: chrono::DateTime::parse_from_rfc3339(&created_at)
                    .unwrap()
                    .with_timezone(&Utc),
            });
        }
        let board = Board {
            id: Uuid::new_v4(),
            identity_id,
            name: "Journal".to_string(),
            position: -2,
            created_at: Utc::now(),
        };
        sqlx::query(
            "INSERT INTO boards (id, identity_id, name, position, created_at, board_kind)
             VALUES (?, ?, ?, ?, ?, 'journal')",
        )
        .bind(board.id.to_string())
        .bind(board.identity_id.to_string())
        .bind(&board.name)
        .bind(board.position)
        .bind(board.created_at.to_rfc3339())
        .execute(&self.0)
        .await?;
        Ok(board)
    }

    pub async fn board_kind(&self, board_id: Uuid) -> Result<String, StorageError> {
        let row = sqlx::query("SELECT board_kind FROM boards WHERE id = ?")
            .bind(board_id.to_string())
            .fetch_optional(&self.0)
            .await?;
        Ok(row
            .map(|r| r.get("board_kind"))
            .unwrap_or_else(|| "regular".to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;

    /// Helper to insert an identity row.
    /// The identities table (migration 0002) requires: id, friendly_name (UNIQUE NOT NULL),
    /// created_at (NOT NULL).
    async fn seed_identity(db: &Db) -> Uuid {
        let id = Uuid::new_v4();
        sqlx::query("INSERT INTO identities (id, friendly_name, created_at) VALUES (?, ?, ?)")
            .bind(id.to_string())
            .bind(format!("ident-{}", id))
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .expect("insert identity");
        id
    }

    #[tokio::test]
    async fn pages_board_idempotent() {
        let db = test_db().await;
        let identity = seed_identity(&db).await;
        let a = db.find_or_create_pages_board(identity).await.unwrap();
        let b = db.find_or_create_pages_board(identity).await.unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(db.board_kind(a.id).await.unwrap(), "pages");
    }

    #[tokio::test]
    async fn journal_board_idempotent() {
        let db = test_db().await;
        let identity = seed_identity(&db).await;
        let a = db.find_or_create_journal_board(identity).await.unwrap();
        let b = db.find_or_create_journal_board(identity).await.unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(db.board_kind(a.id).await.unwrap(), "journal");
    }
}
