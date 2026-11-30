//! Newline-delimited JSON-RPC 2.0 over a Unix domain socket (spec 04, "Transport").
//! The desktop app calls the daemon in-process; the CLI and MCP server use this client.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use wm_types::{AppError, AppResult, ErrorCode};

/// JSON-RPC error code carrying an [`AppError`] in `data`.
const APP_ERROR: i64 = -32000;

/// `$WISEMANN_DATA_DIR`, else `~/Library/Application Support/app.craftmann.wisemann`.
pub fn data_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("WISEMANN_DATA_DIR") {
        return PathBuf::from(d);
    }
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    home.join("Library/Application Support/app.craftmann.wisemann")
}

const BUNDLE_ID: &str = "app.craftmann.wisemann";

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// Where a **server** binds. `$WISEMANN_SOCKET`, else `$HOME/tmp/wm.sock` when running inside the app
/// sandbox (there `$HOME` is the container, and the full container data path is longer than the 104
/// bytes a Unix socket allows), else `<data dir>/run/wm.sock` for a headless daemon.
pub fn socket_path() -> PathBuf {
    if let Some(p) = std::env::var_os("WISEMANN_SOCKET") {
        return PathBuf::from(p);
    }
    let h = home();
    if h.to_string_lossy()
        .contains(&format!("/Library/Containers/{BUNDLE_ID}/Data"))
    {
        return h.join("tmp/wm.sock");
    }
    data_dir().join("run/wm.sock")
}

/// Where a **client** (CLI, MCP) looks, in order: `$WISEMANN_SOCKET` only if set; otherwise the
/// sandboxed app's container, then the headless daemon's data folder.
pub fn socket_candidates() -> Vec<PathBuf> {
    if let Some(p) = std::env::var_os("WISEMANN_SOCKET") {
        return vec![PathBuf::from(p)];
    }
    vec![
        home().join(format!("Library/Containers/{BUNDLE_ID}/Data/tmp/wm.sock")),
        data_dir().join("run/wm.sock"),
    ]
}

/// What the server knows about a connected client.
#[derive(Debug, Clone, Default)]
pub struct Peer {
    /// Declared in `hello`.
    pub name: Option<String>,
    /// Process id of the other end, from the kernel (not declared by the client).
    pub pid: Option<i32>,
}

#[async_trait::async_trait]
pub trait Handler: Send + Sync + 'static {
    async fn handle(&self, peer: &Peer, method: &str, params: Value) -> AppResult<Value>;
}

/// Bind the socket (0600, in a 0700 folder), replacing a stale one. Fails if a daemon answers on it.
pub async fn bind(path: &Path) -> std::io::Result<UnixListener> {
    use std::os::unix::fs::PermissionsExt;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    }
    if path.exists() {
        if UnixStream::connect(path).await.is_ok() {
            return Err(std::io::Error::new(
                std::io::ErrorKind::AddrInUse,
                "another WiseMann daemon is running",
            ));
        }
        std::fs::remove_file(path)?;
    }
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    Ok(listener)
}

pub async fn serve<H: Handler>(listener: UnixListener, handler: Arc<H>) {
    loop {
        let Ok((stream, _)) = listener.accept().await else {
            continue;
        };
        let handler = handler.clone();
        tokio::spawn(async move {
            let _ = serve_connection(stream, handler).await;
        });
    }
}

async fn serve_connection<H: Handler>(stream: UnixStream, handler: Arc<H>) -> std::io::Result<()> {
    // The socket is 0600 in a 0700 folder, so only this user (and root) can connect at all.
    let pid = stream.peer_cred().ok().and_then(|c| c.pid());
    let (r, mut w) = stream.into_split();
    let mut lines = BufReader::new(r).lines();
    let mut peer = Peer { name: None, pid };
    while let Some(line) = lines.next_line().await? {
        if line.trim().is_empty() {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(&line) {
            Err(e) => error_reply(
                Value::Null,
                AppError::new(ErrorCode::InvalidInput, e.to_string()),
            ),
            Ok(req) => {
                let id = req.get("id").cloned().unwrap_or(Value::Null);
                let method = req
                    .get("method")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                let params = req.get("params").cloned().unwrap_or(Value::Null);
                if method == "hello" {
                    peer.name = params
                        .get("client")
                        .and_then(Value::as_str)
                        .map(str::to_owned);
                    json!({ "jsonrpc": "2.0", "id": id, "result": { "ok": true } })
                } else {
                    match handler.handle(&peer, &method, params).await {
                        Ok(v) => json!({ "jsonrpc": "2.0", "id": id, "result": v }),
                        Err(e) => error_reply(id, e),
                    }
                }
            }
        };
        let mut out = serde_json::to_vec(&reply).unwrap_or_default();
        out.push(b'\n');
        w.write_all(&out).await?;
    }
    Ok(())
}

fn error_reply(id: Value, e: AppError) -> Value {
    json!({
        "jsonrpc": "2.0", "id": id,
        "error": { "code": APP_ERROR, "message": e.code.as_str(), "data": e }
    })
}

pub struct Client {
    reader: tokio::io::Lines<BufReader<tokio::net::unix::OwnedReadHalf>>,
    writer: tokio::net::unix::OwnedWriteHalf,
    next_id: u64,
}

impl Client {
    /// Connect and say hello. A missing or dead socket is `ENGINE_UNREACHABLE`-free: callers map
    /// [`ErrorCode::NotFound`] with detail `daemon` to "WiseMann isn't running".
    pub async fn connect(path: &Path, client_name: &str) -> AppResult<Client> {
        let stream = UnixStream::connect(path)
            .await
            .map_err(|e| AppError::new(ErrorCode::NotFound, format!("daemon: {e}")))?;
        let (r, writer) = stream.into_split();
        let mut c = Client {
            reader: BufReader::new(r).lines(),
            writer,
            next_id: 1,
        };
        c.call("hello", json!({ "client": client_name })).await?;
        Ok(c)
    }

    /// Connect to the first socket in [`socket_candidates`] that answers.
    pub async fn connect_default(client_name: &str) -> AppResult<Client> {
        let mut last = AppError::new(ErrorCode::NotFound, "daemon: no socket");
        for path in socket_candidates() {
            match Client::connect(&path, client_name).await {
                Ok(c) => return Ok(c),
                Err(e) => last = e,
            }
        }
        Err(last)
    }

    pub async fn call(&mut self, method: &str, params: Value) -> AppResult<Value> {
        let id = self.next_id;
        self.next_id += 1;
        let io = |e: std::io::Error| AppError::new(ErrorCode::Internal, e.to_string());
        let mut line = serde_json::to_vec(
            &json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }),
        )
        .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
        line.push(b'\n');
        self.writer.write_all(&line).await.map_err(io)?;
        let Some(reply) = self.reader.next_line().await.map_err(io)? else {
            return Err(AppError::new(ErrorCode::Internal, "connection closed"));
        };
        let v: Value = serde_json::from_str(&reply)
            .map_err(|e| AppError::new(ErrorCode::Internal, e.to_string()))?;
        if let Some(err) = v.get("error") {
            let app = err
                .get("data")
                .and_then(|d| serde_json::from_value::<AppError>(d.clone()).ok())
                .unwrap_or_else(|| AppError::new(ErrorCode::Internal, err.to_string()));
            return Err(app);
        }
        Ok(v.get("result").cloned().unwrap_or(Value::Null))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Echo;
    #[async_trait::async_trait]
    impl Handler for Echo {
        async fn handle(&self, peer: &Peer, method: &str, params: Value) -> AppResult<Value> {
            match method {
                "echo" => Ok(json!({ "params": params, "client": peer.name })),
                _ => Err(AppError::new(ErrorCode::UnknownAction, method)),
            }
        }
    }

    #[tokio::test]
    async fn round_trip_and_errors() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join("run/wm.sock");
        let listener = bind(&sock).await.unwrap();
        tokio::spawn(serve(listener, Arc::new(Echo)));
        let mut c = Client::connect(&sock, "test").await.unwrap();
        let v = c.call("echo", json!({"a": 1})).await.unwrap();
        assert_eq!(v["client"], "test");
        assert_eq!(
            c.call("nope", Value::Null).await.unwrap_err().code,
            ErrorCode::UnknownAction
        );
        // A second daemon on the same socket is refused.
        assert!(bind(&sock).await.is_err());
    }

    #[test]
    fn sandbox_socket_path_fits_in_sun_path() {
        // 104 bytes including the NUL on macOS; leave room for a long user name.
        let p = format!(
            "/Users/{}/Library/Containers/{BUNDLE_ID}/Data/tmp/wm.sock",
            "a".repeat(20)
        );
        assert!(p.len() < 104, "{}", p.len());
    }

    #[tokio::test]
    async fn missing_socket_is_not_found() {
        let e = Client::connect(Path::new("/nonexistent/wm.sock"), "t")
            .await
            .err()
            .unwrap();
        assert_eq!(e.code, ErrorCode::NotFound);
    }
}
