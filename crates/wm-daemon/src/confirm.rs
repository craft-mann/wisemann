//! Confirm-tier calls wait here for the user (FR-AGT-07). The desktop UI lists the pending requests
//! and answers them; a request nobody answers is a "no" after the timeout (5 minutes in production).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use tokio::sync::oneshot;
use wm_types::{AppError, AppResult, Confirmation, ErrorCode};

pub struct Confirmations {
    pending: Mutex<HashMap<String, (Confirmation, oneshot::Sender<bool>)>>,
    timeout: Duration,
}

impl Confirmations {
    pub fn new(timeout: Duration) -> Self {
        Confirmations {
            pending: Mutex::default(),
            timeout,
        }
    }

    /// Queue a request and wait for the answer. `false` = denied or timed out.
    pub async fn request(
        &self,
        client: &str,
        action: &str,
        params: &serde_json::Value,
        reads_content: bool,
    ) -> bool {
        let id = wm_store::new_id();
        let (tx, rx) = oneshot::channel();
        let c = Confirmation {
            id: id.clone(),
            client: client.to_owned(),
            action: action.to_owned(),
            params: params.clone(),
            requested_at: wm_store::now(),
            reads_content,
        };
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(id.clone(), (c, tx));
        let answer = tokio::time::timeout(self.timeout, rx).await;
        self.pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&id);
        matches!(answer, Ok(Ok(true)))
    }

    pub fn list(&self) -> Vec<Confirmation> {
        let mut v: Vec<_> = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .map(|(c, _)| c.clone())
            .collect();
        v.sort_by(|a, b| a.requested_at.cmp(&b.requested_at).then(a.id.cmp(&b.id)));
        v
    }

    pub fn answer(&self, id: &str, allow: bool) -> AppResult<()> {
        let Some((_, tx)) = self
            .pending
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(id)
        else {
            return Err(AppError::new(ErrorCode::NotFound, "confirmation"));
        };
        let _ = tx.send(allow);
        Ok(())
    }
}
