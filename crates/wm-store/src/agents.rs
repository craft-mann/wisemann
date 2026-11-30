//! Agent clients (who connected, who is approved) and the activity log (spec 04).

use sqlx::Row;
use wm_types::{ActivityEntry, AgentClient, AppError, AppResult, ErrorCode};

use crate::{internal, new_id, now, Store};

/// How a client is recognised: the name it declares plus the executable the daemon sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientKey {
    pub name: String,
    pub path: String,
}

/// Activity older than this is dropped (the settings screen says "Kept for 30 days").
const KEEP_SECS: i64 = 30 * 24 * 3600;

fn row_to_client(r: &sqlx::sqlite::SqliteRow) -> AgentClient {
    AgentClient {
        id: r.get("id"),
        name: r.get("name"),
        path: r.get("path"),
        approved: r.get::<i64, _>("approved") != 0,
        allow_read: r.get::<i64, _>("allow_read") != 0,
        first_seen: r.get("first_seen"),
        last_used: r.get("last_used"),
    }
}

impl Store {
    /// Find the client, or register it as unapproved the first time it connects. Also stamps `last_used`.
    pub async fn touch_client(&self, key: &ClientKey) -> AppResult<AgentClient> {
        let t = now();
        sqlx::query("INSERT OR IGNORE INTO agent_client (id, name, path, approved, allow_read, first_seen) VALUES (?, ?, ?, 0, 0, ?)")
            .bind(new_id())
            .bind(&key.name)
            .bind(&key.path)
            .bind(t)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        sqlx::query("UPDATE agent_client SET last_used = ? WHERE name = ? AND path = ?")
            .bind(t)
            .bind(&key.name)
            .bind(&key.path)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        let r = sqlx::query("SELECT * FROM agent_client WHERE name = ? AND path = ?")
            .bind(&key.name)
            .bind(&key.path)
            .fetch_one(&self.pool)
            .await
            .map_err(internal)?;
        Ok(row_to_client(&r))
    }

    pub async fn list_clients(&self) -> AppResult<Vec<AgentClient>> {
        let rows =
            sqlx::query("SELECT * FROM agent_client ORDER BY last_used DESC, first_seen DESC")
                .fetch_all(&self.pool)
                .await
                .map_err(internal)?;
        Ok(rows.iter().map(row_to_client).collect())
    }

    /// Approve (or re-approve) a client; `allow_read` lets it read passages without asking each time.
    pub async fn approve_client(&self, id: &str, allow_read: bool) -> AppResult<()> {
        let n = sqlx::query("UPDATE agent_client SET approved = 1, allow_read = ? WHERE id = ?")
            .bind(allow_read as i64)
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?
            .rows_affected();
        if n == 0 {
            return Err(AppError::new(ErrorCode::NotFound, "client"));
        }
        Ok(())
    }

    /// Remove a client; it takes effect on the next call (FR-AGT-06). It must be approved again to return.
    pub async fn remove_client(&self, id: &str) -> AppResult<()> {
        let n = sqlx::query("DELETE FROM agent_client WHERE id = ?")
            .bind(id)
            .execute(&self.pool)
            .await
            .map_err(internal)?
            .rows_affected();
        if n == 0 {
            return Err(AppError::new(ErrorCode::NotFound, "client"));
        }
        Ok(())
    }

    /// Log one call: who, what, and the outcome code. Never parameters or results (FR-AGT-08).
    pub async fn log_activity(&self, client: &str, action: &str, result: &str) -> AppResult<()> {
        sqlx::query("INSERT INTO agent_activity (at, client, action, result) VALUES (?, ?, ?, ?)")
            .bind(now())
            .bind(client)
            .bind(action)
            .bind(result)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    pub async fn list_activity(&self, limit: u32) -> AppResult<Vec<ActivityEntry>> {
        let rows = sqlx::query(
            "SELECT at, client, action, result FROM agent_activity ORDER BY id DESC LIMIT ?",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await
        .map_err(internal)?;
        Ok(rows
            .iter()
            .map(|r| ActivityEntry {
                at: r.get("at"),
                client: r.get("client"),
                action: r.get("action"),
                result: r.get("result"),
            })
            .collect())
    }

    pub async fn clear_activity(&self) -> AppResult<()> {
        sqlx::query("DELETE FROM agent_activity")
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }

    /// Drop entries past the retention window. Called at start.
    pub async fn prune_activity(&self) -> AppResult<()> {
        sqlx::query("DELETE FROM agent_activity WHERE at < ?")
            .bind(now() - KEEP_SECS)
            .execute(&self.pool)
            .await
            .map_err(internal)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn store() -> (tempfile::TempDir, Store) {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("wisemann.db")).await.unwrap();
        (d, s)
    }

    fn key() -> ClientKey {
        ClientKey {
            name: "mcp".into(),
            path: "/Applications/WiseMann.app/Contents/MacOS/wm-mcp".into(),
        }
    }

    #[tokio::test]
    async fn new_clients_start_unapproved_and_are_remembered() {
        let (_d, s) = store().await;
        let a = s.touch_client(&key()).await.unwrap();
        assert!(
            !a.approved && !a.allow_read,
            "FR-AGT-06: a new client is refused until allowed"
        );
        let b = s.touch_client(&key()).await.unwrap();
        assert_eq!(a.id, b.id);
        assert_eq!(s.list_clients().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn approve_then_remove_revokes() {
        let (_d, s) = store().await;
        let c = s.touch_client(&key()).await.unwrap();
        s.approve_client(&c.id, true).await.unwrap();
        let c = s.touch_client(&key()).await.unwrap();
        assert!(c.approved && c.allow_read);
        s.remove_client(&c.id).await.unwrap();
        assert!(
            !s.touch_client(&key()).await.unwrap().approved,
            "removal revokes immediately"
        );
        assert_eq!(
            s.approve_client("nope", false).await.unwrap_err().code,
            ErrorCode::NotFound
        );
    }

    #[tokio::test]
    async fn the_same_name_from_another_path_is_a_different_client() {
        let (_d, s) = store().await;
        let a = s.touch_client(&key()).await.unwrap();
        s.approve_client(&a.id, false).await.unwrap();
        let other = ClientKey {
            name: "mcp".into(),
            path: "/tmp/evil/wm-mcp".into(),
        };
        assert!(!s.touch_client(&other).await.unwrap().approved);
    }

    #[tokio::test]
    async fn activity_logs_codes_only_and_prunes() {
        let (_d, s) = store().await;
        s.log_activity("mcp", "search", "OK").await.unwrap();
        s.log_activity("mcp", "settings_set", "CONFIRMATION_DENIED")
            .await
            .unwrap();
        let log = s.list_activity(10).await.unwrap();
        assert_eq!(log[0].result, "CONFIRMATION_DENIED", "newest first");
        sqlx::query("UPDATE agent_activity SET at = 1")
            .execute(s.pool())
            .await
            .unwrap();
        s.prune_activity().await.unwrap();
        assert!(s.list_activity(10).await.unwrap().is_empty());
        s.log_activity("mcp", "search", "OK").await.unwrap();
        s.clear_activity().await.unwrap();
        assert!(s.list_activity(10).await.unwrap().is_empty());
    }
}
