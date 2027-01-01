//! Cross-module integration tests for `mw-relay` public wiring, limits, and determinism.

use mw_relay::{
    decode, decode_punch, derive_room_code, encode, encode_punch, format_room_code,
    parse_room_code, split_room_target, Agent, AgentEvent, Message, PunchMessage, Refusal, Relay,
    RelayConfig, CONTROL, DATA_OVERHEAD, LOOKUP_LEN, PUNCH_LEN, ROOM_CODE_LEN,
};
use std::net::SocketAddr;

fn v4(last: u8, port: u16) -> SocketAddr {
    SocketAddr::from(([198, 51, 100, last], port))
}

fn v6(last: u16, port: u16) -> SocketAddr {
    SocketAddr::from(([0x2001, 0x0db8, 0, 0, 0, 0, 0, last], port))
}

fn small_config(key: &str, bytes_per_second: u64) -> RelayConfig {
    RelayConfig {
        rooms: 2,
        base_port: 41_000,
        key: key.as_bytes().to_vec(),
        sessions: 2,
        bytes_per_second,
    }
}

fn register(relay: &mut Relay, agent: &mut Agent, host: SocketAddr, now: u64) -> AgentEvent {
    let mut pkt = agent.tick();
    loop {
        let out = relay.receive_all(CONTROL, host, &pkt, now);
        assert_eq!(out.len(), 1, "registration step expects one reply");
        assert_eq!((out[0].socket, out[0].to), (CONTROL, host));
        match agent.receive(&out[0].data) {
            Some(AgentEvent::Send(next)) => pkt = next,
            Some(event) => return event,
            None => panic!("agent failed to decode relay reply"),
        }
    }
}

fn room_socket(relay_base: u16, port: u16) -> usize {
    usize::from(port - relay_base) + 1
}

#[test]
fn config_validation_and_defaults() {
    let def = RelayConfig::default();
    assert_eq!(def.rooms, 16);
    assert_eq!(def.base_port, 40_000);
    assert_eq!(def.sessions, 32);
    assert_eq!(def.bytes_per_second, 5_000_000);
    assert!(def.key.is_empty());

    assert!(Relay::new(RelayConfig {
        rooms: 0,
        ..def.clone()
    })
    .is_err());
    assert!(Relay::new(RelayConfig {
        rooms: 2,
        base_port: u16::MAX,
        ..def.clone()
    })
    .is_err());

    let mut relay = Relay::new(RelayConfig {
        rooms: 1,
        base_port: u16::MAX,
        ..def
    })
    .expect("single room at u16::MAX is valid");
    let mut agent = Agent::new([0x11; 16], String::new());
    assert_eq!(
        register(&mut relay, &mut agent, v4(1, 5000), 0),
        AgentEvent::Registered(u16::MAX)
    );
}

#[test]
fn room_code_lookup_and_punch_wiring_ipv4_and_ipv6() {
    let mut relay = Relay::new(small_config("secret-pass", 4096)).unwrap();
    let room = [0x2a; 16];
    let code = derive_room_code(&room);
    assert_eq!(code.len(), ROOM_CODE_LEN);

    let formatted = format_room_code(&code);
    let user_input = format!("  {} @ 198.51.100.9:4600  ", formatted.to_lowercase());
    let (parsed, target) = split_room_target(&user_input).expect("valid room target");
    assert_eq!((parsed, target), (code, Some("198.51.100.9:4600")));
    assert_eq!(
        split_room_target(&format!("{formatted} @   ")),
        Some((code, None))
    );

    let mut agent = Agent::new(room, "secret-pass".into());
    let (host, client) = (v6(1, 6100), v6(2, 6200));
    let AgentEvent::Registered(port) = register(&mut relay, &mut agent, host, 10) else {
        panic!("host registration failed");
    };

    let lookup = encode(&Message::Lookup { code: parsed });
    assert_eq!(lookup.len(), LOOKUP_LEN);
    let replies = relay.receive_all(CONTROL, client, &lookup, 20);
    assert_eq!(replies.len(), 2);
    assert_eq!((replies[0].socket, replies[0].to), (CONTROL, client));
    assert_eq!(
        decode(&replies[0].data),
        Some(Message::Found { port, host, client })
    );
    assert_eq!((replies[1].socket, replies[1].to), (CONTROL, host));
    assert!(replies[0].data.len() + replies[1].data.len() <= LOOKUP_LEN);
    assert_eq!(
        agent.receive(&replies[1].data),
        Some(AgentEvent::Punch { peer: client })
    );

    let nonce = 0x0102_0304_0506_0708;
    let ping = encode_punch(PunchMessage::Ping(nonce));
    let pong = encode_punch(PunchMessage::Pong(nonce));
    assert_eq!(ping.len(), PUNCH_LEN);
    assert_eq!(decode_punch(&ping), Some(PunchMessage::Ping(nonce)));
    assert_eq!(decode_punch(&pong), Some(PunchMessage::Pong(nonce)));
    assert_eq!(decode_punch(b"MWRP\x03\0\0\0\0\0\0\0\0"), None);
    assert_eq!(decode_punch(&[0u8; PUNCH_LEN]), None);
    for bad in [
        "ABCD0EFG",
        "ABCD1EFG",
        "ABCDIEFG",
        "ABCDOEFG",
        "ABCD\u{00e9}EFG",
    ] {
        assert_eq!(parse_room_code(bad), None, "should reject {bad:?}");
    }
}

#[test]
fn cookie_reset_and_host_migration_preserve_room_port() {
    let mut relay_a = Relay::new(small_config("k", 2048)).unwrap();
    let mut relay_b = Relay::new(small_config("k", 2048)).unwrap();
    let room = [0x33; 16];
    let mut agent = Agent::new(room, "k".into());
    let (host_a, host_b) = (v4(10, 7000), v4(11, 7001));
    let AgentEvent::Registered(port_a) = register(&mut relay_a, &mut agent, host_a, 0) else {
        panic!("initial registration failed");
    };
    let stale_reg = agent.tick();
    let refused = relay_b.receive_all(CONTROL, host_a, &stale_reg, 10);
    assert_eq!(refused.len(), 1);
    assert_eq!(
        agent.receive(&refused[0].data),
        Some(AgentEvent::Refused(Refusal::Cookie))
    );
    assert_eq!(decode(&agent.tick()), Some(Message::Hello));
    let AgentEvent::Registered(_) = register(&mut relay_b, &mut agent, host_a, 20) else {
        panic!("re-registration after cookie reset failed");
    };
    let mut host_agent = Agent::new(room, "k".into());
    let AgentEvent::Registered(first_port) = register(&mut relay_a, &mut host_agent, host_a, 50)
    else {
        panic!("host_a registration failed");
    };
    assert_eq!(first_port, port_a);
    let sock = room_socket(41_000, first_port);
    let client = v4(20, 8000);
    let up = relay_a
        .receive(sock, client, b"hi", 60)
        .expect("client packet forwarded");
    let Some(AgentEvent::Forward { session, .. }) = host_agent.receive(&up.data) else {
        panic!("expected forwarded payload");
    };

    assert_eq!(
        register(&mut relay_a, &mut host_agent, host_b, 70),
        AgentEvent::Refused(Refusal::Cookie)
    );
    let AgentEvent::Registered(migrated_port) = register(&mut relay_a, &mut host_agent, host_b, 70)
    else {
        panic!("host migration failed");
    };
    assert_eq!(migrated_port, first_port);

    let reply = encode(&Message::Data {
        session,
        payload: b"ok",
    });
    assert!(relay_a.receive_all(CONTROL, host_a, &reply, 80).is_empty());
    let down = relay_a.receive_all(CONTROL, host_b, &reply, 80);
    assert_eq!(down.len(), 1);
    assert_eq!(
        (down[0].socket, down[0].to, down[0].data.as_slice()),
        (sock, client, b"ok".as_slice())
    );
}

#[test]
fn forwarding_overhead_session_isolation_and_bidirectional_rate_limits() {
    let mut relay = Relay::new(small_config("", 150)).unwrap();
    let room = [0x44; 16];
    let code = derive_room_code(&room);
    let mut agent = Agent::new(room, String::new());
    let host = v4(1, 9000);
    let c1 = v4(2, 9001);
    let c2 = v4(3, 9002);
    let c3 = v4(4, 9003);
    let AgentEvent::Registered(port) = register(&mut relay, &mut agent, host, 0) else {
        panic!("registration failed");
    };
    let sock = room_socket(41_000, port);

    let up_empty = relay.receive(sock, c1, b"", 0).expect("empty datagram");
    assert_eq!(up_empty.data.len(), DATA_OVERHEAD);
    let Some(AgentEvent::Forward {
        session: s1,
        payload: p1,
    }) = agent.receive(&up_empty.data)
    else {
        panic!("expected empty forward");
    };
    assert!(p1.is_empty());

    let up_c2 = relay.receive(sock, c2, &[1u8; 40], 1).expect("c2 fits");
    assert_eq!(up_c2.data.len(), 40 + DATA_OVERHEAD);
    let Some(AgentEvent::Forward { session: s2, .. }) = agent.receive(&up_c2.data) else {
        panic!("expected c2 forward");
    };
    assert_ne!(s1, s2);

    // Third distinct client exceeds sessions=2 cap.
    assert!(relay.receive(sock, c3, b"x", 2).is_none());

    // Downlink shares the same 150 B/s room budget (40 used so far).
    let down_c1 = encode(&Message::Data {
        session: s1,
        payload: &[2u8; 60],
    });
    let out1 = relay.receive_all(CONTROL, host, &down_c1, 3);
    assert_eq!(out1.len(), 1);
    assert_eq!(out1[0].to, c1);
    // 100 bytes used; a Lookup (96 bytes) must be dropped until the next window.
    let lookup = encode(&Message::Lookup { code });
    assert!(relay.receive_all(CONTROL, c3, &lookup, 4).is_empty());

    // Next 1000 ms window resets budget; answered s1 stays alive past unanswered timeout.
    relay.expire(10_002);
    assert!(relay.receive(sock, c1, b"still-here", 10_003).is_some());
    // Unanswered c2 (seen at 1) expired at 10_002, freeing a slot for c3.
    assert!(relay.receive(sock, c3, b"welcome", 10_004).is_some());

    // Room idle expiration drops the room and its sessions.
    relay.expire(40_004);
    assert!(relay.receive(sock, c1, b"gone", 40_005).is_none());
    let miss = relay.receive_all(CONTROL, c1, &lookup, 40_005);
    assert_eq!(miss.len(), 1);
    assert_eq!(decode(&miss[0].data), Some(Message::NotFound));
}

#[test]
fn invalid_packets_and_deterministic_replay() {
    let run = || {
        let mut relay = Relay::new(small_config("det", 500)).unwrap();
        let mut agent = Agent::new([0x55; 16], "det".into());
        let host = v4(5, 5000);
        let client = v4(6, 5001);
        let AgentEvent::Registered(port) = register(&mut relay, &mut agent, host, 100) else {
            panic!("registration failed");
        };
        let sock = room_socket(41_000, port);

        assert!(relay.receive_all(CONTROL, client, b"bad", 101).is_empty());
        assert!(relay.receive_all(sock + 10, client, b"hi", 101).is_empty());
        assert!(relay.receive_all(sock + 1, client, b"hi", 101).is_empty());
        let unknown_session = encode(&Message::Data {
            session: 999,
            payload: b"ghost",
        });
        assert!(relay
            .receive_all(CONTROL, host, &unknown_session, 102)
            .is_empty());

        // Agent ignores messages not meant for hosts.
        assert_eq!(agent.receive(&encode(&Message::Hello)), None);
        assert_eq!(agent.receive(&encode(&Message::NotFound)), None);
        assert_eq!(
            agent.receive(&encode(&Message::Found { port, host, client })),
            None
        );

        let up = relay.receive(sock, client, b"payload", 105).unwrap();
        let Some(AgentEvent::Forward { session, payload }) = agent.receive(&up.data) else {
            panic!("expected forward");
        };
        (port, session, payload)
    };

    assert_eq!(run(), run());
}
