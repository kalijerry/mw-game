//! `.mwbundle` 现场打包：往返一致性、60 秒环形上限、默认脱敏、畸形输入容错与 `mw-diag/1` 文本输出。

use mw_optrace::bundle::{
    decode, encode, report, BundleError, BundleMeta, InputNetRings, KeySample, LogSample, MsgDir,
    MsgHeader, SnapshotBundle, WINDOW_US,
};
use mw_optrace::text::{Header, Limits, Redactor};
use mw_optrace::{Action, Event, Kind, Outcome, Query, Reject};

fn sample_ops_bytes() -> Vec<u8> {
    let mut e1 = Event::new(Kind::Press, 1, Action::Attack);
    e1.ev = 1;
    e1.t_us = 1_000;
    let mut e2 = Event::new(Kind::Reply, 1, Action::Attack);
    e2.ev = 2;
    e2.t_us = 50_000;
    e2.op = 42;
    e2.outcome = Outcome::NotExecuted;
    e2.reject = Some(Reject {
        rule: 1,
        actual: 4_500.0,
        limit: 4_000.0,
        object: 7,
    });
    mw_optrace::encode(1_798_066_800_000, &[e1, e2])
}

fn sample_bundle() -> SnapshotBundle {
    SnapshotBundle {
        meta: BundleMeta {
            build: "0.2.0-dev".into(),
            os: "macos".into(),
            arch: "aarch64".into(),
            gpu: "SampleGPU".into(),
            remote: true,
            start_unix_ms: 1_798_066_800_000,
            span_us: 60_000_000,
        },
        settings: vec![
            ("fov".into(), "75".into()),
            ("view_distance".into(), "12".into()),
        ],
        keys: vec![KeySample {
            t_us: 100_000,
            key: "KeyW".into(),
            down: true,
            repeat: false,
        }],
        messages: vec![MsgHeader {
            t_us: 120_000,
            dir: MsgDir::Rx,
            kind: "chunks".into(),
            bytes: 1024,
            ok: true,
        }],
        logs: vec![LogSample {
            t_us: 150_000,
            level: "warn".into(),
            target: "mw_net::sync".into(),
            message: "retry chunk request".into(),
        }],
        ops_bytes: sample_ops_bytes(),
        trace_bytes: b"MWTRACE\0placeholder".to_vec(),
        chunks_bytes: Vec::new(),
        save_slice: None,
        mem_dump: None,
        redacted: true,
    }
}

#[test]
fn round_trips_full_bundle_with_and_without_optional_attachments() {
    let mut b = sample_bundle();
    let encoded = encode(&b);
    let decoded = decode(&encoded).expect("应能无损还原");
    assert_eq!(decoded, b);
    assert!(decoded.save_slice.is_none());
    assert!(decoded.mem_dump.is_none());

    b.save_slice = Some(vec![1, 2, 3, 4]);
    b.mem_dump = Some(b"{\"rss_kb\":12345}".to_vec());
    let decoded2 = decode(&encode(&b)).expect("应能还原可选附件");
    assert_eq!(decoded2, b);
}

#[test]
fn ring_enforces_60s_window_and_fixed_capacity() {
    let rings = InputNetRings::new(4, 3, WINDOW_US);
    rings.push_key(1_000_000, "KeyA", true, false);
    rings.push_key(20_000_000, "KeyB", true, false);
    for i in 0..10u64 {
        rings.push_key(65_000_000 + i * 1_000, &format!("Digit{i}"), true, false);
        rings.push_msg(65_000_000 + i * 1_000, MsgDir::Tx, "ping", 16, true);
    }
    let (keys, msgs, cutoff) = rings.snapshot(65_010_000);
    assert_eq!(cutoff, 5_010_000);
    assert_eq!(keys.len(), 4, "按键环超出固定容量应淘汰最旧条目");
    assert_eq!(keys[0].key, "Digit6");
    assert_eq!(msgs.len(), 3, "消息头环超出固定容量应淘汰最旧条目");
    assert_eq!(msgs[2].kind, "ping");

    // 超过 60 秒的条目在快照中被裁掉。
    let (keys_late, msgs_late, _) = rings.snapshot(65_010_000 + WINDOW_US + 1);
    assert!(keys_late.is_empty());
    assert!(msgs_late.is_empty());
}

#[test]
fn default_redaction_strips_names_addresses_homes_tokens_seeds_and_chat() {
    let redactor = Redactor {
        players: vec!["alice_secret".into()],
        homes: vec!["/Users/alice".into()],
    };
    let secret_hex = "0123456789abcdef0123456789abcdef01234567";
    // 运行时拼接构造伪造三段式令牌，避免字面量触发静态密钥扫描。
    let jwt = ["eyJmockHeader", "mockPayloadPart", "mockSignaturePart"].join(".");
    let mut b = SnapshotBundle {
        meta: BundleMeta {
            build: "0.2.0".into(),
            os: "macos".into(),
            gpu: "TestGPU".into(),
            ..Default::default()
        },
        settings: vec![
            ("world_seed".into(), "987654321".into()),
            ("auth_token".into(), "tok-super-secret".into()),
            ("server_addr".into(), "203.0.113.10:25565".into()),
            ("player_name".into(), "alice_secret".into()),
            ("fov".into(), "80".into()),
        ],
        logs: vec![
            LogSample {
                t_us: 1000,
                level: "info".into(),
                target: "net".into(),
                message: format!(
                    "alice_secret connected from 198.51.100.42:9000 home=/Users/alice/mw other=/home/bob/data win=C:\\Users\\carol\\AppData token={secret_hex} ticket=TK-999 seed=424242 Bearer {jwt}"
                ),
            },
            LogSample {
                t_us: 1500,
                level: "warn".into(),
                target: "http".into(),
                message: "GET /join?token=urltok123&ticket=urltkt456 Authorization:Bearer hdrtok789 {\"token\":\"jsontok\",\"password\":\"jsonpw\"} token=\"partA partB\"".into(),
            },
            LogSample {
                t_us: 2000,
                level: "info".into(),
                target: "mw_chat::recv".into(),
                message: "hello private secret chat".into(),
            },
        ],
        ops_bytes: sample_ops_bytes(),
        redacted: false,
        ..Default::default()
    };
    b.redact(&redactor);
    assert!(b.redacted);
    let raw = encode(&b);
    let lossy = String::from_utf8_lossy(&raw);
    let diag = report(&b, Header::default(), &Query::default(), &redactor)
        .render(&Limits::default(), &redactor);

    for forbidden in [
        "alice_secret",
        "198.51.100.42",
        "203.0.113.10",
        "/Users/alice",
        "/home/bob",
        "carol",
        secret_hex,
        "tok-super-secret",
        "TK-999",
        "987654321",
        "424242",
        jwt.as_str(),
        "urltok123",
        "urltkt456",
        "hdrtok789",
        "jsontok",
        "jsonpw",
        "partA",
        "partB",
        "hello private secret chat",
    ] {
        assert!(
            !lossy.contains(forbidden),
            "包内残留敏感串: {forbidden}\n{lossy}"
        );
        assert!(
            !diag.contains(forbidden),
            "文本报告残留敏感串: {forbidden}\n{diag}"
        );
    }
    assert!(diag.starts_with("mw-diag/1 "));
    assert!(diag.contains("== summary =="));
    assert!(diag.contains("== ops =="));
    assert!(diag.contains("== logs =="));
    assert!(diag.contains("fov"));
    assert!(diag.lines().count() <= 200);
    assert!(diag.len() <= 16 * 1024);
}

#[test]
fn rejects_corrupt_truncated_oversized_and_malformed_inputs_without_panic() {
    assert_eq!(decode(b""), Err(BundleError::Magic));
    assert_eq!(
        decode(b"BADMAGIC12345678901234567890"),
        Err(BundleError::Magic)
    );

    let valid = encode(&sample_bundle());
    assert!(matches!(
        decode(&valid[..valid.len() - 1]),
        Err(BundleError::Corrupt(_))
    ));

    let mut bad_ver = valid.clone();
    bad_ver[8] = 99;
    assert_eq!(decode(&bad_ver), Err(BundleError::Version(99)));

    let mut trailing = valid.clone();
    trailing.push(0xAA);
    assert!(matches!(decode(&trailing), Err(BundleError::Corrupt(_))));

    // 畸形超大节长度字段不得触发分配/panic。
    let mut huge = valid[..24].to_vec();
    huge.push(7); // TAG_TRACE
    huge.extend_from_slice(&u32::MAX.to_le_bytes());
    let total = huge.len() as u64;
    huge[16..24].copy_from_slice(&total.to_le_bytes());
    assert_eq!(decode(&huge), Err(BundleError::TooLarge));

    // 重复节报错。
    let mut dup = valid.clone();
    dup.push(6);
    dup.extend_from_slice(&1u32.to_le_bytes());
    dup.push(0);
    let total = dup.len() as u64;
    dup[16..24].copy_from_slice(&total.to_le_bytes());
    assert!(matches!(decode(&dup), Err(BundleError::Corrupt(_))));

    // 伪造非法 UTF-8 节。
    let mut bad_utf8 = b"MWBUNDLE".to_vec();
    bad_utf8.extend_from_slice(&1u16.to_le_bytes());
    bad_utf8.extend_from_slice(&1u16.to_le_bytes());
    bad_utf8.extend_from_slice(&0u32.to_le_bytes());
    bad_utf8.extend_from_slice(&0u64.to_le_bytes());
    bad_utf8.push(2); // TAG_SETTINGS
    bad_utf8.extend_from_slice(&9u32.to_le_bytes());
    bad_utf8.extend_from_slice(&1u32.to_le_bytes()); // count = 1
    bad_utf8.extend_from_slice(&1u16.to_le_bytes());
    bad_utf8.push(0xFF); // invalid UTF-8
    bad_utf8.extend_from_slice(&0u16.to_le_bytes());
    let len = bad_utf8.len() as u64;
    bad_utf8[16..24].copy_from_slice(&len.to_le_bytes());
    assert!(matches!(decode(&bad_utf8), Err(BundleError::Corrupt(_))));
}

#[test]
fn survives_file_round_trip_in_separate_temp_file() {
    let dir = std::env::temp_dir().join(format!("mw-bundle-rt-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("scene.mwbundle");
    let orig = sample_bundle();
    std::fs::write(&path, encode(&orig)).unwrap();
    let read_back = decode(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(read_back, orig);
    let _ = std::fs::remove_dir_all(&dir);
}
