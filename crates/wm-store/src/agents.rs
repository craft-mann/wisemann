//! Agent clients (who connected, who is approved) and the activity log (spec 04).

use rusqlite::params;
use wm_types::{ActivityEntry, AgentClient, AppError, AppResult, ErrorCode};

use crate::{new_id, now, Store};

/// How a client is recognised: the name it declares plus the executable the daemon sees.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientKey {
    pub name: String,
    pub path: String,
}

/// Activity older than this is dropped (the settings screen says "Kept for 30 days").
const KEEP_SECS: i64 = 30 * 24 * 3600;

fn row_to_client(r: &rusqlite::Row) -> rusqlite::Result<AgentClient> {
    Ok(AgentClient {
        id: r.get("id")?,
        name: r.get("name")?,
        path: r.get("path")?,
        approved: r.get::<_, i64>("approved")? != 0,
        allow_read: r.get::<_, i64>("allow_read")? != 0,
        first_seen: r.get("first_seen")?,
        last_used: r.get("last_used")?,
    })
}

impl Store {
    /// Find the client, or register it as unapproved the first time it connects. Also stamps `last_used`.
    pub async fn touch_client(&self, key: &ClientKey) -> AppResult<AgentClient> {
        let (t, key) = (now(), key.clone());
        self.run(move |c| {
            c.execute("INSERT OR IGNORE INTO agent_client (id, name, path, approved, allow_read, first_seen) VALUES (?, ?, ?, 0, 0, ?)",
                params![new_id(), key.name, key.path, t])?;
            c.execute("UPDATE agent_client SET last_used = ? WHERE name = ? AND path = ?", params![t, key.name, key.path])?;
            c.query_row("SELECT * FROM agent_client WHERE name = ? AND path = ?", params![key.name, key.path], row_to_client)
        })
        .await
    }

    pub async fn list_clients(&self) -> AppResult<Vec<AgentClient>> {
        self.run(|c| {
            c.prepare("SELECT * FROM agent_client ORDER BY last_used DESC, first_seen DESC")?
                .query_map([], row_to_client)?
                .collect()
        })
        .await
    }

    /// Approve (or re-approve) a client; `allow_read` lets it read passages without asking each time.
    pub async fn approve_client(&self, id: &str, allow_read: bool) -> AppResult<()> {
        let id = id.to_owned();
        let n = self
            .run(move |c| {
                c.execute(
                    "UPDATE agent_client SET approved = 1, allow_read = ? WHERE id = ?",
                    params![allow_read as i64, id],
                )
            })
            .await?;
        if n == 0 {
            return Err(AppError::new(ErrorCode::NotFound, "client"));
        }
        Ok(())
    }

    /// Remove a client; it takes effect on the next call (FR-AGT-06). It must be approved again to return.
    pub async fn remove_client(&self, id: &str) -> AppResult<()> {
        let id = id.to_owned();
        let n = self
            .run(move |c| c.execute("DELETE FROM agent_client WHERE id = ?", params![id]))
            .await?;
        if n == 0 {
            return Err(AppError::new(ErrorCode::NotFound, "client"));
        }
        Ok(())
    }

    /// Log one call: who, what, and the outcome code. Never parameters or results (FR-AGT-08).
    pub async fn log_activity(&self, client: &str, action: &str, result: &str) -> AppResult<()> {
        let (client, action, result) = (client.to_owned(), action.to_owned(), result.to_owned());
        self.run(move |c| {
            c.execute(
                "INSERT INTO agent_activity (at, client, action, result) VALUES (?, ?, ?, ?)",
                params![now(), client, action, result],
            )
        })
        .await?;
        Ok(())
    }

    pub async fn list_activity(&self, limit: u32) -> AppResult<Vec<ActivityEntry>> {
        self.run(move |c| {
            c.prepare(
                "SELECT at, client, action, result FROM agent_activity ORDER BY id DESC LIMIT ?",
            )?
            .query_map(params![limit as i64], |r| {
                Ok(ActivityEntry {
                    at: r.get("at")?,
                    client: r.get("client")?,
                    action: r.get("action")?,
                    result: r.get("result")?,
                })
            })?
            .collect()
        })
        .await
    }

    pub async fn clear_activity(&self) -> AppResult<()> {
        self.run(|c| c.execute("DELETE FROM agent_activity", []))
            .await?;
        Ok(())
    }

    /// Drop entries past the retention window. Called at start.
    pub async fn prune_activity(&self) -> AppResult<()> {
        self.run(|c| {
            c.execute(
                "DELETE FROM agent_activity WHERE at < ?",
                params![now() - KEEP_SECS],
            )
        })
        .await?;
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
        s.run(|c| c.execute("UPDATE agent_activity SET at = 1", []))
            .await
            .unwrap();
        s.prune_activity().await.unwrap();
        assert!(s.list_activity(10).await.unwrap().is_empty());
        s.log_activity("mcp", "search", "OK").await.unwrap();
        s.clear_activity().await.unwrap();
        assert!(s.list_activity(10).await.unwrap().is_empty());
    }
}
