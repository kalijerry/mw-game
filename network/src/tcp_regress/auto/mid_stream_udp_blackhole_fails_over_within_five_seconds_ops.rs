//! 从 `auto` 拆出：`mid_stream_udp_blackhole_fails_over_within_five_seconds`、`mid_stream_udp_blackhole_during_bulk_body_switches_within_five_seconds`、`high_loss_without_outage_stays_on_quic`。

use super::*;

#[tokio::test(flavor = "multi_thread")]
pub(super) async fn mid_stream_udp_blackhole_fails_over_within_five_seconds() {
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
pub(super) async fn mid_stream_udp_blackhole_during_bulk_body_switches_within_five_seconds() {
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
pub(super) async fn high_loss_without_outage_stays_on_quic() {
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
