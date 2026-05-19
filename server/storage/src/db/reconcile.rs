use crate::db::Db;
use crate::StorageError;
use sqlx::Row;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct NoteTitleRow {
    pub id: Uuid,
    pub board_id: Uuid,
    pub title: Option<Vec<u8>>,
    pub updated_at: String,
}

impl Db {
    /// Bulk-resolve all unresolved page refs whose lowercase title matches.
    /// Returns rows-affected count.
    pub async fn reconcile_unresolved_page_refs(
        &self,
        title: &str,
        note_id: Uuid,
    ) -> Result<u64, StorageError> {
        let r = sqlx::query(
            "UPDATE block_links
                SET target_id = ?, link_kind = 'page_ref'
              WHERE link_kind = 'page_ref_unresolved'
                AND target_kind = 'note'
                AND target_id = ?",
        )
        .bind(note_id.to_string())
        .bind(title.to_lowercase())
        .execute(&self.0)
        .await?;
        Ok(r.rows_affected())
    }

    pub async fn list_titles_for_identity(
        &self,
        identity_id: Uuid,
    ) -> Result<Vec<NoteTitleRow>, StorageError> {
        let rows = sqlx::query(
            "SELECT n.id, n.board_id, n.title, n.updated_at
               FROM notes n
               JOIN boards b ON b.id = n.board_id
              WHERE b.identity_id = ?
              ORDER BY n.updated_at DESC",
        )
        .bind(identity_id.to_string())
        .fetch_all(&self.0)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let id: String = r.get("id");
                let board_id: String = r.get("board_id");
                let title: Option<Vec<u8>> = r.try_get("title").ok().flatten();
                let updated_at: String = r.get("updated_at");
                NoteTitleRow {
                    id: Uuid::parse_str(&id).unwrap(),
                    board_id: Uuid::parse_str(&board_id).unwrap(),
                    title,
                    updated_at,
                }
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::test_db;
    use chrono::Utc;

    #[tokio::test]
    async fn reconcile_flips_unresolved_to_resolved() {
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
        sqlx::query(
            "INSERT INTO boards (id, identity_id, name, position, created_at) VALUES (?,?,?,?,?)",
        )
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
            .bind(b"x".to_vec())
            .bind(Utc::now().to_rfc3339())
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();
        sqlx::query("INSERT INTO block_links (id, source_block_id, target_kind, target_id, link_kind, created_at) VALUES (?,?,?,?,?,?)")
            .bind(Uuid::new_v4().to_string())
            .bind(block.to_string())
            .bind("note")
            .bind("foo bar")
            .bind("page_ref_unresolved")
            .bind(Utc::now().to_rfc3339())
            .execute(&db.0)
            .await
            .unwrap();

        let target_note = Uuid::new_v4();
        let n = db
            .reconcile_unresolved_page_refs("Foo Bar", target_note)
            .await
            .unwrap();
        assert_eq!(n, 1);

        let row =
            sqlx::query("SELECT target_id, link_kind FROM block_links WHERE source_block_id = ?")
                .bind(block.to_string())
                .fetch_one(&db.0)
                .await
                .unwrap();
        assert_eq!(row.get::<String, _>("target_id"), target_note.to_string());
        assert_eq!(row.get::<String, _>("link_kind"), "page_ref");
    }
}
