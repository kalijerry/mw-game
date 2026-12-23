//! 房间码查询、直连隧道转发与打洞失败回退中继的单元测试。
use super::*;
use mw_relay::RelayConfig;

fn free_port() -> u16 {
    UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn spawn_fake_relay(
    room_code: [u8; ROOM_CODE_LEN],
    relay_port: u16,
    host: SocketAddr,
) -> SocketAddr {
    let sock = UdpSocket::bind(("127.0.0.1", free_port())).unwrap();
    let addr = sock.local_addr().unwrap();
    thread::spawn(move || {
        let mut buf = [0; 256];
        while let Ok((n, from)) = sock.recv_from(&mut buf) {
            if let Some(Message::Lookup { code }) = decode(&buf[..n]) {
                let msg = if code == room_code {
                    Message::Found {
                        port: relay_port,
                        host,
                        client: from,
                    }
                } else {
                    Message::NotFound
                };
                let _ = sock.send_to(&encode(&msg), from);
            }
        }
    });
    addr
}

#[test]
fn resolve_room_punches_direct_and_tunnels_packets() {
    let host_sock = UdpSocket::bind("127.0.0.1:0").unwrap();
    let host = host_sock.local_addr().unwrap();
    thread::spawn(move || {
        let mut buf = [0; 1024];
        while let Ok((n, from)) = host_sock.recv_from(&mut buf) {
            match decode_punch(&buf[..n]) {
                Some(PunchMessage::Ping(nonce)) => {
                    let _ = host_sock.send_to(&encode_punch(PunchMessage::Pong(nonce)), from);
                }
                Some(PunchMessage::Pong(_)) => {}
                None => {
                    let mut reply = buf[..n].to_vec();
                    reply.extend_from_slice(b":ok");
                    let _ = host_sock.send_to(&reply, from);
                }
            }
        }
    });
    let code = mw_relay::derive_room_code(&[33; 16]);
    let fallback_port = free_port();
    let relay = spawn_fake_relay(code, fallback_port, host);
    let resolved = resolve_room(relay, code, true).expect("应解析成功");
    assert_eq!(resolved.route, RoomRoute::Direct);
    assert_eq!(
        resolved.relay_fallback,
        SocketAddr::from(([127, 0, 0, 1], fallback_port))
    );
    assert!(resolved.tunnel.is_some());

    let local = UdpSocket::bind("127.0.0.1:0").unwrap();
    local
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    local.send_to(b"hello", resolved.addr).unwrap();
    let mut buf = [0; 256];
    let (n, _) = local.recv_from(&mut buf).unwrap();
    assert_eq!(&buf[..n], b"hello:ok");
}

#[test]
fn resolve_room_falls_back_to_relay_when_punch_fails_or_disabled() {
    let silent_host = UdpSocket::bind("127.0.0.1:0").unwrap();
    let host = silent_host.local_addr().unwrap();
    let code = mw_relay::derive_room_code(&[44; 16]);
    let fallback_port = RelayConfig::default().base_port;
    let relay = spawn_fake_relay(code, fallback_port, host);

    let disabled = resolve_room(relay, code, false).expect("关闭打洞应回退中继");
    assert_eq!(disabled.route, RoomRoute::Relay);
    assert!(disabled.tunnel.is_none());
    assert_eq!(
        disabled.addr,
        SocketAddr::from(([127, 0, 0, 1], fallback_port))
    );

    let timed_out = resolve_room(relay, code, true).expect("打洞超时应回退中继");
    assert_eq!(timed_out.route, RoomRoute::Relay);
    assert!(timed_out.tunnel.is_none());
    assert_eq!(
        timed_out.addr,
        SocketAddr::from(([127, 0, 0, 1], fallback_port))
    );
    drop(silent_host);
}

#[test]
fn resolve_room_reports_missing_room() {
    let code = mw_relay::derive_room_code(&[55; 16]);
    let relay = spawn_fake_relay(code, 40_000, "127.0.0.1:41000".parse().unwrap());
    let err = resolve_room(relay, mw_relay::derive_room_code(&[56; 16]), true)
        .err()
        .expect("未知房间码应报错");
    assert!(!err.is_empty());
}
