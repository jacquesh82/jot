use crate::db::Db;
use crate::StorageError;
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct BlockComment {
    pub id: Uuid,
    pub block_id: Uuid,
    pub author_id: Uuid,
    pub content: Vec<u8>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Db {
    pub async fn insert_block_comment(&self, c: &BlockComment) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO block_comments (id, block_id, author_id, content, created_at, updated_at)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(c.id.to_string())
        .bind(c.block_id.to_string())
        .bind(c.author_id.to_string())
        .bind(&c.content)
        .bind(c.created_at.to_rfc3339())
        .bind(c.updated_at.to_rfc3339())
        .execute(&self.0)
        .await?;
        Ok(())
    }

    pub async fn list_block_comments(
        &self,
        block_id: Uuid,
    ) -> Result<Vec<BlockComment>, StorageError> {
        let rows =
            sqlx::query("SELECT * FROM block_comments WHERE block_id = ? ORDER BY created_at ASC")
                .bind(block_id.to_string())
                .fetch_all(&self.0)
                .await?;
        Ok(rows.iter().map(row_to_comment).collect())
    }

    pub async fn get_block_comment(&self, id: Uuid) -> Result<Option<BlockComment>, StorageError> {
        let row = sqlx::query("SELECT * FROM block_comments WHERE id = ?")
            .bind(id.to_string())
            .fetch_optional(&self.0)
            .await?;
        Ok(row.as_ref().map(row_to_comment))
    }

    pub async fn delete_block_comment(&self, id: Uuid) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM block_comments WHERE id = ?")
            .bind(id.to_string())
            .execute(&self.0)
            .await?;
        Ok(())
    }

    pub async fn count_block_comments(&self, block_id: Uuid) -> Result<i64, StorageError> {
        let row = sqlx::query("SELECT COUNT(*) AS c FROM block_comments WHERE block_id = ?")
            .bind(block_id.to_string())
            .fetch_one(&self.0)
            .await?;
        Ok(row.get::<i64, _>("c"))
    }

    pub async fn comment_counts_for_note(
        &self,
        note_id: Uuid,
    ) -> Result<Vec<(Uuid, i64)>, StorageError> {
        let rows = sqlx::query(
            "SELECT b.id AS block_id, COUNT(c.id) AS n
               FROM blocks b
               LEFT JOIN block_comments c ON c.block_id = b.id
              WHERE b.note_id = ?
              GROUP BY b.id
              HAVING n > 0",
        )
        .bind(note_id.to_string())
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let id: String = r.get("block_id");
                (Uuid::parse_str(&id).unwrap(), r.get::<i64, _>("n"))
            })
            .collect())
    }
}

fn row_to_comment(r: &sqlx::sqlite::SqliteRow) -> BlockComment {
    let id_s: String = r.get("id");
    let block_id_s: String = r.get("block_id");
    let author_id_s: String = r.get("author_id");
    let created: String = r.get("created_at");
    let updated: String = r.get("updated_at");
    BlockComment {
        id: Uuid::parse_str(&id_s).unwrap(),
        block_id: Uuid::parse_str(&block_id_s).unwrap(),
        author_id: Uuid::parse_str(&author_id_s).unwrap(),
        content: r.get("content"),
        created_at: DateTime::parse_from_rfc3339(&created)
            .unwrap()
            .with_timezone(&Utc),
        updated_at: DateTime::parse_from_rfc3339(&updated)
            .unwrap()
            .with_timezone(&Utc),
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
    async fn insert_and_list_comments() {
        let db = test_db().await;
        let block = seed_block(&db).await;
        let now = Utc::now();
        let c = BlockComment {
            id: Uuid::new_v4(),
            block_id: block,
            author_id: Uuid::new_v4(),
            content: b"hello world".to_vec(),
            created_at: now,
            updated_at: now,
        };
        db.insert_block_comment(&c).await.unwrap();
        let listed = db.list_block_comments(block).await.unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].content, b"hello world");
        assert_eq!(db.count_block_comments(block).await.unwrap(), 1);
        let got = db.get_block_comment(c.id).await.unwrap().unwrap();
        assert_eq!(got.id, c.id);
        db.delete_block_comment(c.id).await.unwrap();
        assert_eq!(db.count_block_comments(block).await.unwrap(), 0);
    }
}
