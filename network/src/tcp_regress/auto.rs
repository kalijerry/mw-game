//! “自动”模式：先走 TCP 之后换到 QUIC，以及 UDP 被限速时大回复改走 TCP。
use super::{start, BIG};
use crate::{
    limits::Limits, netsim, session::Reply, snapshot, traffic::Counted, Mode, Session, Transport,
    REQUEST,
};
use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tokio::{
    io::{copy_bidirectional, AsyncReadExt},
    net::{TcpListener, TcpStream, UdpSocket},
    task::JoinSet,
    time::{sleep, timeout, Instant},
};

/// 把 TCP 原样转给 `server`。
async fn forward_tcp(listener: TcpListener, server: SocketAddr) {
    let mut open = JoinSet::new();
    while let Ok((mut near, _)) = listener.accept().await {
        open.spawn(async move {
            if let Ok(mut far) = TcpStream::connect(server).await {
                let _ = copy_bidirectional(&mut near, &mut far).await;
            }
        });
    }
}

/// 只有一个客户端套接字在用时的 UDP 转发；`open` 为假时全部丢弃。
async fn gated_udp(front: UdpSocket, server: SocketAddr, open: Arc<AtomicBool>) {
    let back = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    back.connect(server).await.unwrap();
    let (mut a, mut b, mut peer) = (vec![0; 65536], vec![0; 65536], None);
    loop {
        tokio::select! {
            Ok((n, from)) = front.recv_from(&mut a) => {
                if open.load(Ordering::Relaxed) {
                    peer = Some(from);
                    let _ = back.send(&a[..n]).await;
                }
            }
            Ok(n) = back.recv(&mut b) => {
                if let Some(to) = peer {
                    let _ = front.send_to(&b[..n], to).await;
                }
            }
        }
    }
}

async fn read_all((how, mut reply): (Transport, Counted<Reply>)) -> Transport {
    reply.read_to_end(&mut Vec::new()).await.unwrap();
    how
}

#[tokio::test(flavor = "multi_thread")]
async fn a_session_that_started_on_tcp_moves_to_quic() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let front = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = front.local_addr().unwrap();
    let listener = TcpListener::bind(addr).await.unwrap();
    let open = Arc::new(AtomicBool::new(false));
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));
    tasks.spawn(gated_udp(front, f.addr, open.clone()));

    let session = Session::new(addr, f.trust.clone());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Tcp);
    open.store(true, Ordering::Relaxed);
    let moved = timeout(Duration::from_secs(10), async {
        while session.probe(Mode::Auto).await.unwrap() != Transport::Quic {
            sleep(Duration::from_millis(50)).await;
        }
    });
    moved.await.expect("一直留在 TCP");
    // 指定 TCP 的请求不受影响。
    let (how, _) = session.request(Mode::Tcp, REQUEST).await.unwrap();
    assert_eq!(how, Transport::Tcp);
}

#[tokio::test(flavor = "multi_thread")]
async fn bulk_leaves_a_throttled_udp_path_while_small_requests_stay() {
    let f = start(Limits::default(), Duration::ZERO).await;
    // 一个大回复约 1 MiB，这个速率下要 2 秒左右。
    let line = netsim::Line {
        rtt_ms: 20,
        server_up_mbps: 4.0,
        ..Default::default()
    };
    let udp = netsim::udp(f.addr, line).await.unwrap();
    let listener = TcpListener::bind(udp.addr).await.unwrap();
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));

    let session = Session::new(udp.addr, f.trust.clone());
    let query = snapshot::request(BIG, None).unwrap();
    let begin = Instant::now();
    let mut seen = Vec::new();
    while seen.iter().filter(|&&t| t == Transport::Tcp).count() < 4 {
        assert!(begin.elapsed() < Duration::from_secs(40), "{seen:?}");
        seen.push(read_all(session.request(Mode::Auto, &query).await.unwrap()).await);
    }
    assert_eq!(seen[..4], [Transport::Quic; 4], "先在 QUIC 上量够");
    assert_eq!(
        seen[seen.len() - 4..],
        [Transport::Tcp; 4],
        "换过去就不再来回跳"
    );
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Quic);
}

/// 可在运行中切换丢包率、也能在转发指定包数后切断的 UDP 转发，用于断流与高丢包回归。
struct FaultyUdp {
    open: Arc<AtomicBool>,
    loss_pct: Arc<AtomicU64>,
    rx_count: Arc<AtomicU64>,
    cut_after_rx: Arc<AtomicU64>,
}

impl FaultyUdp {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            open: Arc::new(AtomicBool::new(true)),
            loss_pct: Arc::new(AtomicU64::new(0)),
            rx_count: Arc::new(AtomicU64::new(0)),
            cut_after_rx: Arc::new(AtomicU64::new(0)),
        })
    }
}

async fn faulty_udp(front: UdpSocket, server: SocketAddr, rtt: Duration, fault: Arc<FaultyUdp>) {
    let back = Arc::new(UdpSocket::bind("127.0.0.1:0").await.unwrap());
    back.connect(server).await.unwrap();
    let front = Arc::new(front);
    let (mut a, mut b, mut peer) = (vec![0; 65536], vec![0; 65536], None);
    let mut seed = 0x9e37_79b9_7f4a_7c15u64;
    let mut next_drop = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed % 100
    };
    let (out_tx, mut out_rx) = tokio::sync::mpsc::unbounded_channel::<(Instant, bool, Vec<u8>)>();
    let (peer_slot, mut peer_rx) = tokio::sync::mpsc::unbounded_channel::<SocketAddr>();
    let (f_send, b_send) = (front.clone(), back.clone());
    tokio::spawn(async move {
        let mut to_peer = None;
        while let Some((at, to_server, data)) = out_rx.recv().await {
            tokio::time::sleep_until(at).await;
            while let Ok(p) = peer_rx.try_recv() {
                to_peer = Some(p);
            }
            if to_server {
                let _ = b_send.send(&data).await;
            } else if let Some(to) = to_peer {
                let _ = f_send.send_to(&data, to).await;
            }
        }
    });
    let half = rtt / 2;
    loop {
        tokio::select! {
            Ok((n, from)) = front.recv_from(&mut a) => {
                if !fault.open.load(Ordering::Relaxed) { continue; }
                if peer != Some(from) {
                    peer = Some(from);
                    let _ = peer_slot.send(from);
                }
                if next_drop() < fault.loss_pct.load(Ordering::Relaxed) { continue; }
                let _ = out_tx.send((Instant::now() + half, true, a[..n].to_vec()));
            }
            Ok(n) = back.recv(&mut b) => {
                if peer.is_none() || !fault.open.load(Ordering::Relaxed) { continue; }
                let seen = fault.rx_count.fetch_add(1, Ordering::Relaxed) + 1;
                let cut = fault.cut_after_rx.load(Ordering::Relaxed);
                if cut > 0 && seen >= cut {
                    fault.open.store(false, Ordering::Relaxed);
                    continue;
                }
                if next_drop() < fault.loss_pct.load(Ordering::Relaxed) { continue; }
                let _ = out_tx.send((Instant::now() + half, false, b[..n].to_vec()));
            }
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn mid_stream_udp_blackhole_fails_over_within_five_seconds() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let front = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = front.local_addr().unwrap();
    let listener = TcpListener::bind(addr).await.unwrap();
    let open = Arc::new(AtomicBool::new(true));
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));
    tasks.spawn(gated_udp(front, f.addr, open.clone()));

    let session = Session::new(addr, f.trust.clone());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Quic);
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Quic);

    // 中途彻底切断 UDP，同一个请求应在 5 秒内自动换到 TCP。
    open.store(false, Ordering::Relaxed);
    let begin = Instant::now();
    let how = timeout(Duration::from_secs(6), session.probe(Mode::Auto))
        .await
        .expect("timed out waiting for failover")
        .unwrap();
    let elapsed = begin.elapsed();
    assert_eq!(how, Transport::Tcp);
    assert!(
        elapsed < Duration::from_secs(5),
        "failover took {elapsed:?}"
    );

    // 切换后后续请求立刻走 TCP，不再等探测超时。
    let next = Instant::now();
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Tcp);
    assert!(next.elapsed() < Duration::from_secs(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn mid_stream_udp_blackhole_during_bulk_body_switches_within_five_seconds() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let front = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = front.local_addr().unwrap();
    let listener = TcpListener::bind(addr).await.unwrap();
    let fault = FaultyUdp::new();
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));
    tasks.spawn(faulty_udp(
        front,
        f.addr,
        Duration::from_millis(20),
        fault.clone(),
    ));

    let session = Session::new(addr, f.trust.clone());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Quic);
    // 在大回复传回几个包后彻底断流：读回复阶段也应在 5 秒内退出并标记 QUIC 已断。
    let seen = fault.rx_count.load(Ordering::Relaxed);
    fault.cut_after_rx.store(seen + 5, Ordering::Relaxed);
    let query = snapshot::request(BIG, None).unwrap();
    let begin = Instant::now();
    let (how, mut reply) = timeout(Duration::from_secs(6), session.request(Mode::Auto, &query))
        .await
        .expect("request hung after blackhole")
        .unwrap();
    assert_eq!(how, Transport::Quic);
    let err = timeout(Duration::from_secs(6), reply.read_to_end(&mut Vec::new()))
        .await
        .expect("bulk read hung after blackhole");
    assert!(err.is_err());
    assert!(
        begin.elapsed() < Duration::from_secs(5),
        "stall lasted {:?}",
        begin.elapsed()
    );
    let next = Instant::now();
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Tcp);
    assert!(next.elapsed() < Duration::from_secs(1));
}

#[tokio::test(flavor = "multi_thread")]
async fn high_loss_without_outage_stays_on_quic() {
    let f = start(Limits::default(), Duration::ZERO).await;
    let front = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let addr = front.local_addr().unwrap();
    let listener = TcpListener::bind(addr).await.unwrap();
    let fault = FaultyUdp::new();
    let mut tasks = JoinSet::new();
    tasks.spawn(forward_tcp(listener, f.addr));
    tasks.spawn(faulty_udp(
        front,
        f.addr,
        Duration::from_millis(120),
        fault.clone(),
    ));

    let session = Session::new(addr, f.trust.clone());
    assert_eq!(session.probe(Mode::Auto).await.unwrap(), Transport::Quic);
    // 建连后切到单向 25% 丢包（往返约 44% 丢包），持续超过判死时长也不得误切 TCP。
    fault.loss_pct.store(25, Ordering::Relaxed);
    let begin = Instant::now();
    // 机器快或丢得少时 20 次用不了多久，所以接着探到丢包阶段确实超过判死时长为止。
    let mut i = 0;
    while i < 20 || begin.elapsed() < Duration::from_secs(4) {
        let how = session.probe(Mode::Auto).await.unwrap();
        assert_eq!(how, Transport::Quic, "false failover on probe {i}");
        i += 1;
    }
}
