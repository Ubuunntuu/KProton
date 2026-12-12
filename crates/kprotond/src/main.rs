//! kprotond — unprivileged per-user KProton service. Runs as the desktop user
//! (systemd --user unit in packaging/), never as root.
use kproton_core::{paths, Config};
use kproton_ipc::{decode_request, handlers, Envelope, ErrorCode, Response, PROTOCOL_VERSION, MAX_FRAME};
use std::os::unix::fs::PermissionsExt;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader};
use tokio::net::{UnixListener, UnixStream};
use std::sync::Arc;

async fn serve(stream: UnixStream, cfg: Arc<Config>, uid: u32) {
    match stream.peer_cred() {
        Ok(c) if c.uid() == uid => {}
        other => { tracing::warn!(?other, "rejecting connection from foreign uid"); return; }
    }
    let (r, mut w) = stream.into_split();
    let mut r = BufReader::new(r).take(u64::MAX);
    let mut line = String::new();
    loop {
        line.clear();
        // Bound each frame: read at most MAX_FRAME+1 bytes.
        r.set_limit(MAX_FRAME as u64 + 1);
        match r.read_line(&mut line).await { Ok(0) | Err(_) => return, Ok(_) => {} }
        let resp = if !line.ends_with('\n') && line.len() > MAX_FRAME {
            let e = Envelope { v: PROTOCOL_VERSION, id: 0, body: Response::Error { code: ErrorCode::FrameTooLarge, message: "frame too large".into() } };
            let _ = w.write_all(format!("{}\n", serde_json::to_string(&e).unwrap()).as_bytes()).await;
            return;
        } else {
            match decode_request(line.trim_end()) {
                Err(e) => e,
                Ok(req) => {
                    let cfg = cfg.clone();
                    let body = req.body.clone();
                    // Detection does blocking file I/O; keep it off the reactor.
                    let res = tokio::task::spawn_blocking(move || handlers::handle(&body, &cfg)).await;
                    let body = match res {
                        Ok(Ok(result)) => Response::Ok { result },
                        Ok(Err(m)) => Response::Error { code: ErrorCode::Internal, message: m },
                        Err(_) => Response::Error { code: ErrorCode::Internal, message: "handler panicked".into() },
                    };
                    Envelope { v: PROTOCOL_VERSION, id: req.id, body }
                }
            }
        };
        let Ok(mut s) = serde_json::to_string(&resp) else { return };
        s.push('\n');
        if w.write_all(s.as_bytes()).await.is_err() { return; }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cfg = match Config::default_path() { Some(p) => Config::load(&p)?, None => Config::default() };
    kproton_core::logging::init(&cfg.log_level, cfg.log_json);
    let dir = paths::runtime_dir().ok_or("XDG_RUNTIME_DIR is not set; refusing to create a socket elsewhere")?;
    std::fs::create_dir_all(&dir)?;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700))?;
    let sock = dir.join("kprotond.sock");
    if sock.exists() {
        if UnixStream::connect(&sock).await.is_ok() { return Err("another kprotond is already running".into()); }
        std::fs::remove_file(&sock)?;
    }
    let listener = UnixListener::bind(&sock)?;
    std::fs::set_permissions(&sock, std::fs::Permissions::from_mode(0o600))?;
    let uid = std::fs::metadata(&dir).map(|m| std::os::unix::fs::MetadataExt::uid(&m))?;
    tracing::info!(socket = %sock.display(), "kprotond listening");
    let cfg = Arc::new(cfg);
    // systemd stops services with SIGTERM; handle it like Ctrl-C so the socket is removed.
    let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        tokio::select! {
            r = listener.accept() => match r {
                Ok((s, _)) => { tokio::spawn(serve(s, cfg.clone(), uid)); }
                Err(e) => tracing::error!(%e, "accept failed"),
            },
            _ = tokio::signal::ctrl_c() => break,
            _ = term.recv() => break,
        }
    }
    let _ = std::fs::remove_file(&sock);
    tracing::info!("kprotond stopped");
    Ok(())
}
