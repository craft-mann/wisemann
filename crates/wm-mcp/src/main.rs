//! `wm-mcp`: MCP server on stdio. Launched by MCP clients or `wisemann mcp`.

use serde_json::Value;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use wm_i18n::{Locale, Strings};

#[tokio::main]
async fn main() -> std::io::Result<()> {
    let strings = Strings::new(Locale::from_env());
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    let mut out = tokio::io::stdout();
    // One connection to the daemon, opened on first use and kept for the session.
    let client = tokio::sync::Mutex::new(None::<wm_ipc::Client>);
    while let Some(line) = lines.next_line().await? {
        let Ok(msg) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let reply = wm_mcp::handle(msg, &strings, |name, args| {
            let client = &client;
            async move {
                let mut g = client.lock().await;
                if g.is_none() {
                    *g = Some(wm_ipc::Client::connect_default("mcp").await?);
                }
                let r = g.as_mut().expect("just set").call(&name, args).await;
                if matches!(&r, Err(e) if e.code == wm_types::ErrorCode::Internal) {
                    *g = None; // reconnect next time
                }
                r
            }
        })
        .await;
        if let Some(r) = reply {
            let mut b = serde_json::to_vec(&r).unwrap_or_default();
            b.push(b'\n');
            out.write_all(&b).await?;
            out.flush().await?;
        }
    }
    Ok(())
}
