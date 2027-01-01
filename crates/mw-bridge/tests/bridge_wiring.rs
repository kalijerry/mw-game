use mw_bridge::{
    format_event, parse_inbound, Backoff, BridgeEvent, DecodeError, EventKind, Outbox, Parsed,
    Query,
};

const ALL_KINDS: [EventKind; 9] = [
    EventKind::PowerLost,
    EventKind::PowerBack,
    EventKind::StoreFull,
    EventKind::Starved,
    EventKind::OrderDone,
    EventKind::OrderLate,
    EventKind::RequestPosted,
    EventKind::RequestClosed,
    EventKind::Chat,
];

fn sample_event(kind: EventKind, at_ms: u64, amount: u64) -> BridgeEvent {
    BridgeEvent {
        at_ms,
        base_name: "东港仓库".into(),
        kind,
        amount,
        author: Some("值班员".into()),
        text: Some("线路已切换".into()),
    }
}

fn frame_payload(json_body: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(1 + json_body.len() + 8);
    bytes.push(1);
    bytes.extend_from_slice(json_body);
    let sum = bytes
        .iter()
        .fold(0xcbf2_9ce4_8422_2325u64, |h, &b| {
            (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
        })
        .to_le_bytes();
    bytes.extend_from_slice(&sum);
    bytes
}

#[test]
fn decode_rejects_version_corrupt_and_invariant_violations() {
    assert_eq!(Outbox::decode(&[]), Err(DecodeError::Version));
    assert_eq!(Outbox::decode(&[1, 2, 3]), Err(DecodeError::Version));

    let valid = Outbox::new().encode();
    let mut wrong_ver = valid.clone();
    wrong_ver[0] = 2;
    assert_eq!(Outbox::decode(&wrong_ver), Err(DecodeError::Version));

    let mut bad_crc = valid;
    let last = bad_crc.len() - 1;
    bad_crc[last] ^= 0x80;
    assert_eq!(Outbox::decode(&bad_crc), Err(DecodeError::Corrupt));

    let bad_json = frame_payload(br#"{"tokens":20,"refill_ms":0"#);
    assert_eq!(Outbox::decode(&bad_json), Err(DecodeError::Invalid));

    let unknown_field =
        frame_payload(br#"{"tokens":20,"refill_ms":0,"queue":[],"merged":0,"extra":1}"#);
    assert_eq!(Outbox::decode(&unknown_field), Err(DecodeError::Invalid));

    let over_tokens = frame_payload(br#"{"tokens":21,"refill_ms":0,"queue":[],"merged":0}"#);
    assert_eq!(Outbox::decode(&over_tokens), Err(DecodeError::Invalid));

    let one_ev = serde_json::to_string(&sample_event(EventKind::PowerLost, 0, 0)).unwrap();
    let over_queue = format!(
        r#"{{"tokens":20,"refill_ms":0,"queue":[{}],"merged":0}}"#,
        vec![one_ev.as_str(); 21].join(",")
    );
    assert_eq!(
        Outbox::decode(&frame_payload(over_queue.as_bytes())),
        Err(DecodeError::Invalid)
    );

    let partial_with_merged = format!(
        r#"{{"tokens":20,"refill_ms":0,"queue":[{}],"merged":2}}"#,
        one_ev
    );
    assert_eq!(
        Outbox::decode(&frame_payload(partial_with_merged.as_bytes())),
        Err(DecodeError::Invalid)
    );

    let full_with_merged = format!(
        r#"{{"tokens":20,"refill_ms":0,"queue":[{}],"merged":3}}"#,
        vec![one_ev.as_str(); 20].join(",")
    );
    let mut restored = Outbox::decode(&frame_payload(full_with_merged.as_bytes())).unwrap();
    let drained = restored.poll(0, 0);
    assert_eq!(drained.len(), 20);
    assert_eq!(restored.poll(3_000, 0), ["[自动转发] 另有 3 条事件已合并"]);
}

#[test]
fn refill_preserves_remainder_and_prevents_full_bucket_hoarding() {
    let mut box_a = Outbox::new();
    // 满桶在较晚时刻轮询后，不积攒额外额度。
    assert!(box_a.poll(120_000, 0).is_empty());
    for i in 0..20 {
        box_a.push(sample_event(EventKind::OrderDone, i * 60_000, i + 1));
    }
    let first = box_a.poll(120_000, 0);
    assert_eq!(first.len(), 20);
    assert_eq!(first[0], "[自动转发] 东港仓库：订单完成 ×1（00:00）");
    assert_eq!(first[19], "[自动转发] 东港仓库：订单完成 ×20（00:19）");

    // 半周期内不补充，满周期后仅补 1 枚令牌，且余数保留到下一轮。
    box_a.push(sample_event(EventKind::PowerLost, 0, 0));
    assert!(box_a.poll(122_999, 0).is_empty());
    assert_eq!(box_a.poll(125_000, 0), ["[自动转发] 另有 1 条事件已合并"]);
    // 125_000 时 refill_ms 推进到 123_000，保留了 2_000ms 余数，126_000 即可再出 1 条。
    box_a.push(sample_event(EventKind::PowerBack, 0, 0));
    assert!(box_a.poll(125_999, 0).is_empty());
    assert_eq!(box_a.poll(126_000, 0), ["[自动转发] 另有 1 条事件已合并"]);
}

#[test]
fn backward_clock_and_channel_isolation() {
    let mut ch1 = Outbox::new();
    let mut ch2 = Outbox::new();
    for _ in 0..20 {
        ch1.push(sample_event(EventKind::StoreFull, 0, 0));
    }
    assert_eq!(ch1.poll(30_000, 0).len(), 20);
    ch1.push(sample_event(EventKind::OrderLate, 0, 0));

    // 时钟回拨不会下溢，也不会提前补充令牌。
    assert!(ch1.poll(29_999, 0).is_empty());
    assert!(ch1.poll(0, 0).is_empty());
    assert!(ch1.poll(32_999, 0).is_empty());
    assert_eq!(ch1.poll(33_000, 0), ["[自动转发] 另有 1 条事件已合并"]);

    // 另一通道独立持有满桶。
    ch2.push(sample_event(EventKind::RequestClosed, 3_600_000, 0));
    assert_eq!(ch2.poll(0, 0), ["[自动转发] 东港仓库：需求已关闭（01:00）"]);
}

#[test]
fn merged_counter_saturates_at_u64_max() {
    let json = format!(
        r#"{{"tokens":1,"refill_ms":0,"queue":[],"merged":{}}}"#,
        u64::MAX
    );
    let mut box_sat = Outbox::decode(&frame_payload(json.as_bytes())).unwrap();
    box_sat.push(sample_event(EventKind::PowerLost, 0, 0));
    box_sat.push(sample_event(EventKind::PowerBack, 0, 0));
    assert_eq!(
        box_sat.poll(0, 0),
        [format!("[自动转发] 另有 {} 条事件已合并", u64::MAX)]
    );
    assert!(box_sat.poll(3_000, 0).is_empty());
}

#[test]
fn drained_overflow_keeps_existing_queue_order() {
    let raw = serde_json::to_string(&sample_event(EventKind::PowerLost, 0, 0)).unwrap();
    let json = format!(r#"{{"tokens":1,"refill_ms":0,"queue":[{raw},{raw},{raw}],"merged":0}}"#);
    let mut box_lim = Outbox::decode(&frame_payload(json.as_bytes())).unwrap();
    assert_eq!(box_lim.poll(0, 0), ["[自动转发] 东港仓库：停电（00:00）"]);
    assert!(box_lim.poll(2_999, 0).is_empty());
    assert_eq!(box_lim.poll(3_000, 0), ["[自动转发] 另有 2 条事件已合并"]);
}

#[test]
fn determinism_across_save_and_replay() {
    let mut direct = Outbox::new();
    let mut checkpointed = Outbox::new();
    let times = [0u64, 1_500, 3_000, 4_500, 9_000, 60_000];
    for (step, &now) in times.iter().enumerate() {
        let count = if step == 0 { 23 } else { 2 };
        for i in 0..count {
            let kind = ALL_KINDS[(step + i) % ALL_KINDS.len()];
            let ev = sample_event(kind, (step * 60_000) as u64, (i + 1) as u64);
            direct.push(ev.clone());
            checkpointed.push(ev);
        }
        let saved = checkpointed.encode();
        checkpointed = Outbox::decode(&saved).unwrap();
        assert_eq!(direct.poll(now, 480), checkpointed.poll(now, 480));
        assert_eq!(direct.encode(), checkpointed.encode());
    }
}

#[test]
fn format_chat_controls_none_fields_and_utf8_boundaries() {
    let empty_chat = BridgeEvent {
        at_ms: 99_999,
        base_name: "忽略基地名".into(),
        kind: EventKind::Chat,
        amount: 0,
        author: None,
        text: None,
    };
    assert_eq!(format_event(&empty_chat, 480), "[自动转发] ：");

    let control_chat = BridgeEvent {
        at_ms: 0,
        base_name: String::new(),
        kind: EventKind::Chat,
        amount: 0,
        author: Some("甲\u{202e}\u{2066}\0乙".into()),
        text: Some("前\t中\n后\u{2069}\x1b!".into()),
    };
    assert_eq!(
        format_event(&control_chat, 0),
        "[自动转发] 甲   乙：前 中 后  !"
    );

    let emojis = BridgeEvent {
        text: Some("😀".repeat(51)),
        author: Some("丙".into()),
        ..empty_chat.clone()
    };
    assert_eq!(
        format_event(&emojis, 0),
        format!("[自动转发] 丙：{}", "😀".repeat(50))
    );

    let boundary = BridgeEvent {
        text: Some("a".repeat(199) + "字"),
        author: Some("丁".into()),
        ..empty_chat
    };
    assert_eq!(
        format_event(&boundary, 0),
        format!("[自动转发] 丁：{}", "a".repeat(199))
    );
}

#[test]
fn format_midnight_wrap_zero_amount_and_serde_roundtrip() {
    let late = sample_event(EventKind::Starved, 23 * 3_600_000 + 59 * 60_000, 0);
    assert_eq!(
        format_event(&late, 2),
        "[自动转发] 东港仓库：0 台机器缺料停机（00:01）"
    );
    let zero_order = sample_event(EventKind::OrderDone, 0, 0);
    assert_eq!(
        format_event(&zero_order, 0),
        "[自动转发] 东港仓库：订单完成 ×0（00:00）"
    );
    let zero_req = sample_event(EventKind::RequestPosted, 0, 0);
    assert_eq!(
        format_event(&zero_req, 0),
        "[自动转发] 东港仓库：新需求 ×0（00:00）"
    );

    for kind in ALL_KINDS {
        let ev = sample_event(kind, 123_456, 7);
        let raw = serde_json::to_vec(&ev).unwrap();
        let back: BridgeEvent = serde_json::from_slice(&raw).unwrap();
        assert_eq!(back, ev);
    }
}

#[test]
fn parse_inbound_boundaries_separators_and_backoff_relation() {
    assert_eq!(parse_inbound(""), Parsed::NotCommand);
    assert_eq!(parse_inbound(" !基地 东港"), Parsed::NotCommand);
    assert_eq!(parse_inbound("!"), Parsed::Malformed);

    // "!基地 " 占 8 字节，加上 192 字节恰好达到 200 字节上限。
    let exact_200 = format!("!基地 {}", "a".repeat(192));
    assert_eq!(exact_200.len(), 200);
    assert_eq!(
        parse_inbound(&exact_200),
        Parsed::Query(Query::BaseStatus {
            base: "a".repeat(192),
        })
    );
    let over_200 = format!("!基地 {}", "a".repeat(193));
    assert_eq!(over_200.len(), 201);
    assert_eq!(parse_inbound(&over_200), Parsed::Malformed);

    for sep in ['\r', '\n', '\u{0085}', '\u{2028}', '\u{2029}'] {
        let bad = format!("!基地 东港{sep}甲");
        assert_eq!(parse_inbound(&bad), Parsed::Malformed);
    }
    for write in ["!下单", "!关机 东港", "!开机 东港", "!设置 参数"] {
        assert_eq!(parse_inbound(write), Parsed::WriteRefused);
    }
    assert_eq!(
        parse_inbound("!库存 铜线 东港仓库"),
        Parsed::Query(Query::Stock {
            item: "铜线".into(),
            base: "东港仓库".into(),
        })
    );

    assert_eq!(Backoff::delay_ms(1), Some(3_000));
    for n in 1..Backoff::MAX_ATTEMPTS {
        let cur = Backoff::delay_ms(n).unwrap();
        let next = Backoff::delay_ms(n + 1).unwrap();
        assert_eq!(next, cur * 2);
    }
    assert_eq!(Backoff::delay_ms(Backoff::MAX_ATTEMPTS + 1), None);
}
