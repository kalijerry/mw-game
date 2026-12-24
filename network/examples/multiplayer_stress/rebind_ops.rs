//! 从 `main` 拆出：`rebind`、`check_limit`、`check_reconnect`。

use super::*;

pub(super) async fn rebind(addr: SocketAddr, mode: Mode, id: &Identity) -> Result<Server> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        match Server::bind(addr, mode, id).await {
            Ok(s) => return Ok(s),
            Err(_) if tokio::time::Instant::now() < deadline => {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
            Err(e) => return Err(e),
        }
    }
}

pub(super) async fn check_limit(mode: Mode, id: &Identity) -> Result<()> {
    let cap = 64usize;
    let limits = Limits {
        connections: cap,
        peer_connections: 200,
        peer_requests: 200,
        ..Limits::default()
    };
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id)
        .await?
        .with_limits(limits)?;
    let (addr, stop) = (server.local_addr(), server.shutdown_handle());
    let run = tokio::spawn(server.run());
    let trust = Trust::Pinned(id.fingerprint());
    let mut held = Vec::with_capacity(cap);
    for _ in 0..cap {
        let s = Session::new(addr, trust.clone());
        s.probe(mode).await?;
        held.push(s);
    }
    let extra: Vec<_> = (0..16)
        .map(|_| {
            let trust = trust.clone();
            tokio::spawn(async move {
                tokio::time::timeout(
                    Duration::from_secs(10),
                    Session::new(addr, trust).probe(mode),
                )
                .await
            })
        })
        .collect();
    let mut refused = 0usize;
    for h in extra {
        if let Ok(Err(err)) = h.await? {
            if mode == Mode::Quic {
                ensure!(
                    RequestError::of(&err) == Some(RequestError::Busy),
                    "{err:#}"
                );
            }
            refused += 1;
        }
    }
    ensure!(refused == 16, "{mode:?} expected 16 refused, got {refused}");
    held[0].probe(mode).await?;
    stop.trigger();
    run.await??;
    println!("limit_{mode:?}: cap={cap} refused={refused}/16 held_ok=true");
    Ok(())
}

pub(super) async fn check_reconnect(mode: Mode, id: &Identity) -> Result<()> {
    let limits = Limits {
        app_idle: Duration::from_millis(300),
        ..Limits::default()
    };
    let server = Server::bind("127.0.0.1:0".parse()?, mode, id)
        .await?
        .with_limits(limits)?;
    let (addr, limiter, stop) = (
        server.local_addr(),
        server.limiter(),
        server.shutdown_handle(),
    );
    let run = tokio::spawn(server.run());
    let s = Session::new(addr, Trust::Pinned(id.fingerprint()));
    s.probe(mode).await?;
    tokio::time::sleep(Duration::from_millis(600)).await;
    s.probe(mode).await?;
    ensure!(limiter.accepted_connections() == 2, "{mode:?} idle");
    stop.trigger();
    run.await??;
    let server2 = rebind(addr, mode, id).await?;
    let (limiter2, stop2) = (server2.limiter(), server2.shutdown_handle());
    let run2 = tokio::spawn(server2.run());
    s.probe(mode).await?;
    ensure!(limiter2.accepted_connections() == 1, "{mode:?} restart");
    stop2.trigger();
    run2.await??;
    println!("reconnect_{mode:?}: idle_reconnect=ok restart_reconnect=ok");
    Ok(())
}
