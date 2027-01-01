//! Pure-CPU integration tests for `mw-relayd` public API wiring and config validation.
//!
//! No sockets are bound, no threads are spawned, and no wall-clock, random,
//! filesystem, or unsafe code is used.

use mw_relay::{decode, encode, Agent, AgentEvent, Message, Refusal, Relay, RelayConfig, CONTROL};
use std::{
    io,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr},
};

fn v4(last: u8, port: u16) -> SocketAddr {
    SocketAddr::from(([198, 51, 100, last], port))
}

fn register(relay: &mut Relay, agent: &mut Agent, host: SocketAddr, now: u64) -> AgentEvent {
    let mut packet = agent.tick();
    loop {
        let out = relay.receive_all(CONTROL, host, &packet, now);
        assert_eq!(out.len(), 1, "registration step expects one reply");
        assert_eq!((out[0].socket, out[0].to), (CONTROL, host));
        match agent.receive(&out[0].data) {
            Some(AgentEvent::Send(next)) => packet = next,
            Some(event) => return event,
            None => panic!("agent failed to decode relay reply"),
        }
    }
}

fn assert_serve_config_rejected(ip: IpAddr, control: u16, config: RelayConfig, label: &str) {
    let err = mw_relayd::serve(ip, control, config)
        .expect_err(&format!("{label}: serve should reject invalid config"));
    assert_eq!(
        err.kind(),
        io::ErrorKind::Other,
        "{label}: expected ErrorKind::Other"
    );
    assert!(
        !err.to_string().is_empty(),
        "{label}: error message should be non-empty"
    );
}

#[test]
fn serve_rejects_invalid_configs_before_binding() {
    let v4_loopback = IpAddr::V4(Ipv4Addr::LOCALHOST);
    let v6_loopback = IpAddr::V6(Ipv6Addr::LOCALHOST);
    let base = RelayConfig {
        key: b"relay-key".to_vec(),
        sessions: 8,
        bytes_per_second: 64_000,
        ..RelayConfig::default()
    };

    assert_serve_config_rejected(
        v4_loopback,
        4600,
        RelayConfig {
            rooms: 0,
            ..base.clone()
        },
        "zero rooms v4",
    );
    assert_serve_config_rejected(
        v6_loopback,
        4600,
        RelayConfig {
            rooms: 0,
            ..base.clone()
        },
        "zero rooms v6",
    );
    assert_serve_config_rejected(
        v4_loopback,
        4600,
        RelayConfig {
            rooms: 2,
            base_port: u16::MAX,
            ..base.clone()
        },
        "two rooms at u16::MAX",
    );
    assert_serve_config_rejected(
        v4_loopback,
        4600,
        RelayConfig {
            rooms: 5,
            base_port: u16::MAX - 3,
            ..base.clone()
        },
        "port range overflow by one",
    );
    assert_serve_config_rejected(
        v6_loopback,
        4600,
        RelayConfig {
            rooms: usize::from(u16::MAX) + 2,
            base_port: 0,
            ..base
        },
        "room count exceeds port space",
    );
}

#[test]
fn public_api_signatures_stay_wired() {
    type ServeFn = fn(IpAddr, u16, RelayConfig) -> io::Result<()>;
    type JoinFn<F> = fn(SocketAddr, SocketAddr, [u8; 16], String, F) -> io::Result<()>;
    type JoinWithOptionsFn<F> =
        fn(SocketAddr, SocketAddr, [u8; 16], String, bool, F) -> io::Result<()>;

    fn check_serve(_: ServeFn) {}
    fn check_join<F: FnMut(u16)>(_: JoinFn<F>) {}
    fn check_join_with_options<F: FnMut(u16)>(_: JoinWithOptionsFn<F>) {}

    check_serve(mw_relayd::serve);
    check_join::<fn(u16)>(mw_relayd::join);
    check_join_with_options::<fn(u16)>(mw_relayd::join_with_options);
    assert_eq!(CONTROL, 0);
}

#[test]
fn key_and_full_refusals_match_join_error_branches() {
    let config = RelayConfig {
        rooms: 1,
        base_port: 42_000,
        key: b"shared-secret".to_vec(),
        sessions: 2,
        bytes_per_second: 16_384,
    };
    let mut relay = Relay::new(config).expect("valid single-room config");

    // Wrong key yields Refusal::Key (mapped to an error by mw_relayd::join).
    let mut wrong_key = Agent::new([0x10; 16], "wrong".into());
    assert_eq!(
        register(&mut relay, &mut wrong_key, v4(1, 5000), 0),
        AgentEvent::Refused(Refusal::Key)
    );

    // Correct key claims the only available room slot.
    let mut first = Agent::new([0x11; 16], "shared-secret".into());
    assert_eq!(
        register(&mut relay, &mut first, v4(2, 5001), 10),
        AgentEvent::Registered(42_000)
    );

    // Second distinct room hits Refusal::Full while the slot is active.
    let mut second = Agent::new([0x22; 16], "shared-secret".into());
    assert_eq!(
        register(&mut relay, &mut second, v4(3, 5002), 20),
        AgentEvent::Refused(Refusal::Full)
    );

    // After room idle expiry (30s), the slot becomes available again.
    relay.expire(30_011);
    assert_eq!(
        register(&mut relay, &mut second, v4(3, 5002), 30_012),
        AgentEvent::Registered(42_000)
    );
}

#[test]
fn answered_session_idle_expiry_and_downlink_routing() {
    let base_port = 43_000;
    let config = RelayConfig {
        rooms: 2,
        base_port,
        key: Vec::new(),
        sessions: 2,
        bytes_per_second: 16_384,
    };
    let mut relay = Relay::new(config).expect("valid config");
    let mut agent = Agent::new([0x31; 16], String::new());
    let host = v4(10, 6000);
    let client = v4(11, 6001);

    let AgentEvent::Registered(port) = register(&mut relay, &mut agent, host, 0) else {
        panic!("expected host registration");
    };
    let room_sock = usize::from(port - base_port) + 1;

    // Client sends first datagram -> relay assigns a session id.
    let up = relay
        .receive(room_sock, client, b"ping", 100)
        .expect("uplink should be forwarded");
    let Some(AgentEvent::Forward { session, payload }) = agent.receive(&up.data) else {
        panic!("expected Forward event");
    };
    assert_eq!(payload, b"ping");

    // Host replies -> marks the session as answered.
    let down_msg = encode(&Message::Data {
        session,
        payload: b"pong",
    });
    let down = relay.receive_all(CONTROL, host, &down_msg, 200);
    assert_eq!(down.len(), 1);
    assert_eq!(
        (down[0].socket, down[0].to, down[0].data.as_slice()),
        (room_sock, client, b"pong".as_slice())
    );

    // Keep the room alive while advancing past 90s session idle window.
    for tick in [20_000, 40_000, 60_000, 80_000] {
        let keepalive = agent.tick();
        let out = relay.receive_all(CONTROL, host, &keepalive, tick);
        assert_eq!(out.len(), 1);
        assert_eq!(
            agent.receive(&out[0].data),
            Some(AgentEvent::Registered(port))
        );
    }

    // At 90_201 ms, the answered session (last seen at 200 ms) has expired.
    relay.expire(90_201);
    let stale_down = encode(&Message::Data {
        session,
        payload: b"late",
    });
    assert!(relay
        .receive_all(CONTROL, host, &stale_down, 90_202)
        .is_empty());

    // Sanity check decode on a control reply frame produced by agent.
    assert_eq!(decode(&encode(&Message::Hello)), Some(Message::Hello));
}
