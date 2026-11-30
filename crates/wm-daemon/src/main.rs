//! `wm-daemon`: headless daemon (also started by `wisemann daemon`).

use wm_daemon::Daemon;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let data = wm_ipc::data_dir();
    std::fs::create_dir_all(&data)?;
    let socket = wm_ipc::socket_path();
    eprintln!(
        "wm-daemon: data {} socket {}",
        data.display(),
        socket.display()
    );
    Daemon::open(data).await?.serve(&socket).await?;
    Ok(())
}
