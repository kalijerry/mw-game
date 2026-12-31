//! 真实套接字验证房间码查询、双向打洞直连与打洞失败回退中继。
use mw_relay::{
    decode, decode_punch, derive_room_code, encode, encode_punch, Message, PunchMessage,
    RelayConfig,
};
use std::{
    net::{SocketAddr, UdpSocket},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

fn free_port() -> u16 {
    UdpSocket::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

fn spawn_echo() -> SocketAddr {
    let echo = UdpSocket::bind("127.0.0.1:0").unwrap();
    let addr = echo.local_addr().unwrap();
    thread::spawn(move || {
        let mut buf = [0; 2048];
        while let Ok((n, from)) = echo.recv_from(&mut buf) {
            let mut reply = buf[..n].to_vec();
            reply.extend_from_slice(format!("@{from}").as_bytes());
            let _ = echo.send_to(&reply, from);
        }
    });
    addr
}

fn lookup(sock: &UdpSocket, relay: SocketAddr, code: [u8; 8]) -> Message<'static> {
    sock.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    sock.send_to(&encode(&Message::Lookup { code }), relay)
        .unwrap();
    let mut buf = [0; 256];
    let (n, _) = sock.recv_from(&mut buf).unwrap();
    match decode(&buf[..n]).unwrap() {
        Message::NotFound => Message::NotFound,
        Message::Found { port, host, client } => Message::Found { port, host, client },
        other => panic!("意外回复：{other:?}"),
    }
}

fn start_stack(room: [u8; 16], allow_direct: bool) -> (SocketAddr, u16, SocketAddr) {
    let server = spawn_echo();
    let control = free_port();
    let config = RelayConfig {
        rooms: 2,
        base_port: free_port(),
        key: b"k".to_vec(),
        ..RelayConfig::default()
    };
    let ip = "127.0.0.1".parse().unwrap();
    thread::spawn(move || mw_relayd::serve(ip, control, config));
    let relay = (ip, control).into();
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        mw_relayd::join_with_options(relay, server, room, "k".into(), allow_direct, move |port| {
            let _ = tx.send(port);
        })
    });
    let port = rx.recv_timeout(Duration::from_secs(10)).expect("没登记上");
    (relay, port, server)
}

#[test]
fn two_clients_punch_direct_by_room_code() {
    let room = [11; 16];
    let code = derive_room_code(&room);
    let (relay, port, _) = start_stack(room, true);
    let probe = UdpSocket::bind("127.0.0.1:0").unwrap();
    assert_eq!(
        lookup(&probe, relay, derive_room_code(&[12; 16])),
        Message::NotFound
    );

    let mut seen_echo_peers = Vec::new();
    for name in ["alice", "bob"] {
        let client = UdpSocket::bind("127.0.0.1:0").unwrap();
        let Message::Found {
            port: got_port,
            host,
            ..
        } = lookup(&client, relay, code)
        else {
            panic!("应查到房间");
        };
        assert_eq!(got_port, port);
        client
            .set_read_timeout(Some(Duration::from_millis(200)))
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(3);
        let mut punched = false;
        let mut buf = [0; 256];
        while Instant::now() < deadline {
            // 房主要先收到中继的打洞通知才认这个地址，早到的包会被丢掉，所以要重发。
            client
                .send_to(&encode_punch(PunchMessage::Ping(42)), host)
                .unwrap();
            if let Ok((n, from)) = client.recv_from(&mut buf) {
                if from == host && decode_punch(&buf[..n]) == Some(PunchMessage::Pong(42)) {
                    punched = true;
                    break;
                }
            }
        }
        assert!(punched, "{name} 应打洞成功");
        client.send_to(name.as_bytes(), host).unwrap();
        // 房主自己发的探测包和多出来的应答也会排在回包前面，跳过。
        let (n, from) = loop {
            let (n, from) = client.recv_from(&mut buf).unwrap();
            if decode_punch(&buf[..n]).is_none() {
                break (n, from);
            }
        };
        assert_eq!(from, host, "回包应直接来自房主套接字");
        let text = String::from_utf8_lossy(&buf[..n]).into_owned();
        let (body, peer) = text.split_once('@').unwrap();
        assert_eq!(body, name);
        seen_echo_peers.push(peer.to_owned());
    }
    assert_ne!(seen_echo_peers[0], seen_echo_peers[1]);
}

#[test]
fn failed_punch_falls_back_to_relay() {
    let room = [21; 16];
    let code = derive_room_code(&room);
    let (relay, port, _) = start_stack(room, false);
    let client = UdpSocket::bind("127.0.0.1:0").unwrap();
    let Message::Found {
        port: got_port,
        host,
        ..
    } = lookup(&client, relay, code)
    else {
        panic!("应查到房间");
    };
    assert_eq!(got_port, port);
    client
        .set_read_timeout(Some(Duration::from_millis(300)))
        .unwrap();
    client
        .send_to(&encode_punch(PunchMessage::Ping(77)), host)
        .unwrap();
    let mut buf = [0; 256];
    assert!(client.recv_from(&mut buf).is_err(), "关闭直连后打洞应失败");

    let relay_room = SocketAddr::new(relay.ip(), got_port);
    client
        .set_read_timeout(Some(Duration::from_secs(3)))
        .unwrap();
    client.send_to(b"via-relay", relay_room).unwrap();
    let (n, from) = client.recv_from(&mut buf).unwrap();
    assert_eq!(from, relay_room);
    assert!(String::from_utf8_lossy(&buf[..n]).starts_with("via-relay@"));
}
