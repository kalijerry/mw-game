//! 动态弱网模拟的单元测试：参数规范化、预设、UDP 与 TCP 在线启停与延迟恢复。

use super::*;
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream, UdpSocket},
};

#[test]
fn config_sanitizes_bounds_and_includes_cross_country_preset() {
    let ctrl = Control::default();
    assert!(!ctrl.is_enabled());
    assert!(!ctrl.active_line().is_active());

    ctrl.set(Config {
        enabled: true,
        line: Line {
            rtt_ms: 99_999,
            loss: f64::NAN,
            server_up_mbps: -5.0,
            client_up_mbps: f64::INFINITY,
        },
    });
    let got = ctrl.active_line();
    assert_eq!(got.rtt_ms, MAX_RTT_MS);
    assert_eq!(got.loss, 0.0);
    assert_eq!(got.server_up_mbps, 0.0);
    assert_eq!(got.client_up_mbps, 0.0);

    let cross = find_preset("cross_country").expect("应包含跨国线路预设");
    assert!(cross.line.rtt_ms >= 150);
    let weak = find_preset("weak").expect("应包含 250ms/3% 弱网预设");
    assert_eq!(weak.line.rtt_ms, 250);
    assert!((weak.line.loss - 0.03).abs() < 1e-6);

    // 极小正速率应夹紧到 MIN_MBPS，超大速率夹紧到 MAX_MBPS，避免 Duration 溢出 panic 或连接冻结。
    for tiny in [1e-300_f64, 1e-25_f64, 1e-10_f64] {
        let line = Line {
            rtt_ms: 0,
            loss: 0.0,
            server_up_mbps: tiny,
            client_up_mbps: tiny,
        }
        .sanitized();
        assert_eq!(line.server_up_mbps, MIN_MBPS);
        assert_eq!(line.client_up_mbps, MIN_MBPS);
        assert!(serialize_duration(1460, tiny) <= MAX_SERIALIZE);
        let mut free_at = Instant::now();
        let now = free_at;
        let wait = control::schedule_delay(&ctrl, line, tiny, 65536, &mut free_at, now)
            .expect("首次发送不应丢弃");
        assert!(wait <= MAX_SERIALIZE);
    }
    let huge = Line {
        rtt_ms: 0,
        loss: 0.0,
        server_up_mbps: 1e12,
        client_up_mbps: 1e12,
    }
    .sanitized();
    assert_eq!(huge.server_up_mbps, MAX_MBPS);
    assert_eq!(huge.client_up_mbps, MAX_MBPS);
}

#[tokio::test]
async fn udp_relay_toggles_latency_loss_and_recovers_live() {
    let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let server_addr = server.local_addr().unwrap();
    let echo = tokio::spawn(async move {
        let mut buf = [0u8; 64];
        while let Ok((n, from)) = server.recv_from(&mut buf).await {
            let _ = server.send_to(&buf[..n], from).await;
        }
    });

    let ctrl = Control::default();
    let relay = Relay::start(server_addr, ctrl.clone()).await.unwrap();
    let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    client.connect(relay.addr()).await.unwrap();

    let ping = async || {
        let t0 = Instant::now();
        client.send(b"ping").await.unwrap();
        let mut buf = [0u8; 16];
        let n = client.recv(&mut buf).await.unwrap();
        assert_eq!(&buf[..n], b"ping");
        t0.elapsed()
    };

    // 初始关闭：本机直通应远低于 50ms。
    assert!(ping().await < Duration::from_millis(50));
    assert!(relay.server_bytes() >= 4);

    // 运行中开启 250ms：往返立即抬高到接近 250ms。
    ctrl.set(Config {
        enabled: true,
        line: Line {
            rtt_ms: 250,
            loss: 0.0,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        },
    });
    assert!(ping().await >= Duration::from_millis(190));

    // 开启极小正速率：应夹紧到 MIN_MBPS，不 panic、不长期冻结。
    ctrl.set(Config {
        enabled: true,
        line: Line {
            rtt_ms: 0,
            loss: 0.0,
            server_up_mbps: 1e-300,
            client_up_mbps: 1e-25,
        },
    });
    assert!(ping().await < Duration::from_millis(200));

    // 开启 100% 丢包：丢弃计数递增。
    let before_drop = ctrl.dropped();
    ctrl.set(Config {
        enabled: true,
        line: Line {
            rtt_ms: 20,
            loss: 1.0,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        },
    });
    client.send(b"drop").await.unwrap();
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert!(ctrl.dropped() > before_drop);

    // 关掉模拟：无需重连，往返立即恢复。
    ctrl.set(Config::default());
    assert!(ping().await < Duration::from_millis(50));

    echo.abort();
}

#[tokio::test]
async fn tcp_relay_toggles_latency_and_recovers_on_same_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let server_addr = listener.local_addr().unwrap();
    let echo = tokio::spawn(async move {
        if let Ok((mut s, _)) = listener.accept().await {
            let _ = s.set_nodelay(true);
            let mut buf = [0u8; 64];
            while let Ok(n @ 1..) = s.read(&mut buf).await {
                if s.write_all(&buf[..n]).await.is_err() {
                    break;
                }
            }
        }
    });

    let ctrl = Control::default();
    let relay = Relay::start(server_addr, ctrl.clone()).await.unwrap();
    let mut client = TcpStream::connect(relay.addr()).await.unwrap();
    client.set_nodelay(true).unwrap();

    async fn roundtrip(client: &mut TcpStream) -> Duration {
        let t0 = Instant::now();
        client.write_all(b"ping").await.unwrap();
        let mut buf = [0u8; 4];
        client.read_exact(&mut buf).await.unwrap();
        assert_eq!(&buf, b"ping");
        t0.elapsed()
    }

    assert!(roundtrip(&mut client).await < Duration::from_millis(50));

    ctrl.set(Config {
        enabled: true,
        line: Line {
            rtt_ms: 250,
            loss: 0.0,
            server_up_mbps: 0.0,
            client_up_mbps: 0.0,
        },
    });
    assert!(roundtrip(&mut client).await >= Duration::from_millis(190));

    ctrl.set(Config::default());
    assert!(roundtrip(&mut client).await < Duration::from_millis(50));
    assert!(relay.server_bytes() >= 12);

    echo.abort();
}
