//! 跨模块接线集成测试：覆盖 actions、time、codec 与查询/事件接口的联动语义。
use mw_board::*;

const VERSION: u8 = 1;

fn fnv1a(data: &[u8]) -> u64 {
    data.iter().fold(0xcbf2_9ce4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
    })
}

fn frame_with_valid_checksum(version: u8, json_body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + json_body.len() + 8);
    out.push(version);
    out.extend_from_slice(json_body);
    let sum = fnv1a(&out);
    out.extend_from_slice(&sum.to_le_bytes());
    out
}

fn strip_envelope(encoded: &[u8]) -> &[u8] {
    &encoded[1..encoded.len() - 8]
}

#[test]
fn time_regression_rejected_without_mutating_state_or_timers() {
    let mut b = Board::new();
    let id = b
        .post(1, 10, "gear", 100, "主线需求", Some(1000), 500)
        .unwrap();
    let snap = b.clone();

    assert_eq!(
        b.post(1, 10, "plate", 10, "", None, 499),
        Err(BoardError::BadArgument)
    );
    assert_eq!(b.claim(id, 20, 499), Err(BoardError::BadArgument));
    assert_eq!(b.unclaim(id, 20, 499), Err(BoardError::BadArgument));
    assert_eq!(b.deposit(id, 1, 499), Err(BoardError::BadArgument));
    assert_eq!(b.close(id, 10, 499), Err(BoardError::BadArgument));
    assert_eq!(b.cancel(id, 10, 499), Err(BoardError::BadArgument));
    assert_eq!(b, snap);

    // tick 遇时间倒退时静默忽略，不产生事件。
    b.tick(499);
    assert_eq!(b, snap);

    // 迟到留言允许写入并按 (at_ms, seq) 排序，同时完整保留在编解码中。
    assert_eq!(b.say(id, 10, "较晚", 500), Ok(1));
    assert_eq!(b.say(id, 20, "迟到", 450), Ok(2));
    let thread: Vec<_> = b.thread(id).into_iter().map(|m| (m.at_ms, m.seq)).collect();
    assert_eq!(thread, [(450, 2), (500, 1)]);
    let restored = Board::decode(&b.encode()).unwrap();
    assert_eq!(restored, b);
    assert_eq!(restored.thread(id), b.thread(id));
}

#[test]
fn post_validation_and_immediate_past_due_expiry() {
    let mut b = Board::new();
    assert_eq!(
        b.post(1, 10, "   ", 10, "", None, 100),
        Err(BoardError::BadArgument)
    );
    assert_eq!(
        b.post(1, 10, "wire", 0, "", None, 100),
        Err(BoardError::BadArgument)
    );
    assert!(b.list(1).is_empty());
    assert!(b.drain_events().is_empty());

    // due_ms < now_ms 时 schedule 应于同刻立即置为 Expired。
    let expired_id = b.post(1, 10, "wire", 5, "", Some(99), 100).unwrap();
    assert_eq!(expired_id, 1);
    assert_eq!(b.get(expired_id).unwrap().state, ReqState::Expired);
    assert_eq!(
        b.drain_events(),
        [
            BoardEvent::Posted { id: expired_id },
            BoardEvent::Expired { id: expired_id },
        ]
    );
    let hist: Vec<_> = b.history(expired_id).map(|h| (h.at_ms, h.event)).collect();
    assert_eq!(
        hist,
        [
            (100, BoardEvent::Posted { id: expired_id }),
            (100, BoardEvent::Expired { id: expired_id }),
        ]
    );

    // due_ms == now_ms 仍为 Open，直到 now_ms + 1 才过期。
    let open_id = b.post(1, 10, "bolt", 5, "", Some(100), 100).unwrap();
    assert_eq!(b.get(open_id).unwrap().state, ReqState::Open);
    assert_eq!(Board::decode(&b.encode()).unwrap(), b);

    b.tick(101);
    assert_eq!(b.get(open_id).unwrap().state, ReqState::Expired);
}

#[test]
fn reclaim_after_unclaim_past_due_and_codec_timer_parity() {
    let mut b = Board::new();
    let id = b.post(1, 1, "shaft", 100, "", Some(1000), 0).unwrap();
    b.claim(id, 20, 100).unwrap();
    b.deposit(id, 40, 200).unwrap();
    b.unclaim(id, 20, 300).unwrap();
    assert_eq!(b.get(id).unwrap().state, ReqState::Open);

    // 交期未过，再次接单并带入历史进度时间戳。
    let results = b.claim_simultaneous(id, &[40, 30, 30], 900);
    assert_eq!(
        results,
        [
            (30, Ok(())),
            (30, Err(BoardError::AlreadyClaimed)),
            (40, Err(BoardError::AlreadyClaimed)),
        ]
    );
    assert_eq!(b.get(id).unwrap().claimed_by, Some(30));

    let mut restored = Board::decode(&b.encode()).unwrap();
    assert_eq!(restored, b);

    let timeout_at = 900 + CLAIM_TIMEOUT_MS;
    for board in [&mut b, &mut restored] {
        board.tick(timeout_at - 1);
        assert_eq!(board.get(id).unwrap().state, ReqState::Claimed);
        board.tick(timeout_at);
        assert_eq!(board.get(id).unwrap().state, ReqState::Expired);
        assert_eq!(board.get(id).unwrap().filled, 40);
    }
    assert_eq!(restored, b);
    let tail: Vec<_> = b.drain_events().into_iter().rev().take(2).collect();
    assert_eq!(
        tail,
        [BoardEvent::Expired { id }, BoardEvent::ClaimTimeout { id }]
    );
}

#[test]
fn codec_rejects_semantic_corruption_even_with_valid_checksum() {
    let mut b = Board::new();
    let id = b.post(1, 10, "gear", 10, "note", Some(5000), 0).unwrap();
    b.claim(id, 20, 10).unwrap();
    b.deposit(id, 10, 20).unwrap();
    let encoded = b.encode();
    let json = std::str::from_utf8(strip_envelope(&encoded)).unwrap();

    // 1. 版本号不匹配
    let bad_ver = frame_with_valid_checksum(VERSION + 1, json.as_bytes());
    assert_eq!(Board::decode(&bad_ver), Err(BoardError::BadArgument));

    // 2. Request 含未知字段（deny_unknown_fields）
    let mut unknown_field = json.to_owned();
    let needle = "\"note\":\"note\"";
    assert!(unknown_field.contains(needle));
    unknown_field = unknown_field.replace(needle, "\"note\":\"note\",\"extra\":1");
    let bad_field = frame_with_valid_checksum(VERSION, unknown_field.as_bytes());
    assert_eq!(Board::decode(&bad_field), Err(BoardError::BadArgument));

    // 3. drained 越界
    let mut val: serde_json::Value = serde_json::from_str(json).unwrap();
    let hist_len = val[4].as_array().unwrap().len();
    val[1] = serde_json::json!(hist_len + 1);
    let bad_drained = frame_with_valid_checksum(VERSION, &serde_json::to_vec(&val).unwrap());
    assert_eq!(Board::decode(&bad_drained), Err(BoardError::BadArgument));

    // 4. requests.filled 与 history 回放不一致
    let mut val: serde_json::Value = serde_json::from_str(json).unwrap();
    val[2]["1"]["filled"] = serde_json::json!(9);
    let bad_filled = frame_with_valid_checksum(VERSION, &serde_json::to_vec(&val).unwrap());
    assert_eq!(Board::decode(&bad_filled), Err(BoardError::BadArgument));

    // 5. history 含孤立 Delivered 事件
    let mut val: serde_json::Value = serde_json::from_str(json).unwrap();
    val[4]
        .as_array_mut()
        .unwrap()
        .push(serde_json::json!({"at_ms": 25, "event": {"Delivered": {"id": 1}}}));
    let bad_delivered = frame_with_valid_checksum(VERSION, &serde_json::to_vec(&val).unwrap());
    assert_eq!(Board::decode(&bad_delivered), Err(BoardError::BadArgument));

    // 6. clock 已越过自动关闭时刻但 history 缺少 Closed 事件
    let mut val: serde_json::Value = serde_json::from_str(json).unwrap();
    val[0] = serde_json::json!(20 + AUTO_CLOSE_MS);
    let bad_clock = frame_with_valid_checksum(VERSION, &serde_json::to_vec(&val).unwrap());
    assert_eq!(Board::decode(&bad_clock), Err(BoardError::BadArgument));
}

#[test]
fn guards_after_terminal_states_and_messages_remain_writable() {
    let mut b = Board::new();
    let id_cancelled = b.post(1, 10, "a", 10, "", Some(500), 0).unwrap();
    let id_expired = b.post(2, 10, "b", 10, "", Some(100), 0).unwrap();
    let id_delivered = b.post(1, 10, "c", 10, "", None, 0).unwrap();

    assert_eq!(b.unclaim(id_cancelled, 10, 1), Err(BoardError::NotClaimer));
    b.claim(id_cancelled, 20, 5).unwrap();
    b.cancel(id_cancelled, 10, 10).unwrap();
    b.deposit(id_delivered, 10, 10).unwrap();

    // 跨团队列表与历史过滤
    assert_eq!(
        b.list(1).iter().map(|r| r.id).collect::<Vec<_>>(),
        [id_cancelled, id_delivered]
    );
    assert_eq!(
        b.list(2).iter().map(|r| r.id).collect::<Vec<_>>(),
        [id_expired]
    );
    assert!(b
        .history(id_cancelled)
        .all(|h| h.event.id() == id_cancelled));

    b.tick(200);
    assert_eq!(b.get(id_expired).unwrap().state, ReqState::Expired);
    assert_eq!(b.claim(id_cancelled, 20, 200), Err(BoardError::Finished));
    assert_eq!(b.claim(id_expired, 20, 200), Err(BoardError::Finished));
    assert_eq!(b.claim(id_delivered, 20, 200), Err(BoardError::Finished));
    assert_eq!(b.close(id_cancelled, 10, 200), Err(BoardError::Finished));
    assert_eq!(b.close(id_expired, 10, 200), Err(BoardError::Finished));

    // 终态后仍可留言，且编解码无损往返。
    assert_eq!(b.say(id_cancelled, 20, "已取消", 201), Ok(1));
    assert_eq!(b.say(id_expired, 10, "已过期", 202), Ok(1));
    b.close(id_delivered, 10, 203).unwrap();
    assert_eq!(b.say(id_delivered, 10, "已结单", 204), Ok(1));

    b.drain_events();
    b.tick(u64::MAX);
    assert!(b.drain_events().is_empty());
    assert_eq!(Board::decode(&b.encode()).unwrap(), b);
}

#[test]
fn single_jump_matches_stepped_ticks_with_codec_roundtrips() {
    let mut b = Board::new();
    let open_never = b.post(1, 1, "iron", 10, "", None, 0).unwrap();
    let expiring = b.post(2, 1, "copper", 10, "", Some(500), 0).unwrap();
    let delivering = b.post(1, 2, "gear", 10, "", None, 0).unwrap();
    let cancelling = b.post(2, 2, "plate", 10, "", Some(800), 0).unwrap();
    let timing_out = b.post(1, 3, "pipe", 10, "", None, 0).unwrap();

    b.cancel(cancelling, 2, 50).unwrap();
    b.deposit(delivering, 10, 100).unwrap();
    b.claim(timing_out, 30, 100).unwrap();
    b.deposit(timing_out, 3, 200).unwrap();
    b.drain_events();

    let mut stepped = b.clone();
    for t in [
        150,
        500,
        501,
        1000,
        100 + AUTO_CLOSE_MS - 1,
        100 + AUTO_CLOSE_MS,
        200 + CLAIM_TIMEOUT_MS - 1,
        200 + CLAIM_TIMEOUT_MS,
        u64::MAX - 1,
    ] {
        stepped.tick(t);
        stepped = Board::decode(&stepped.encode()).unwrap();
    }

    b.tick(u64::MAX - 1);
    assert_eq!(stepped, b);
    assert_eq!(stepped.encode(), b.encode());
    assert_eq!(stepped.drain_events(), b.drain_events());
    assert_eq!(b.get(open_never).unwrap().state, ReqState::Open);
    assert_eq!(b.get(expiring).unwrap().state, ReqState::Expired);
    assert_eq!(b.get(delivering).unwrap().state, ReqState::Closed);
    assert_eq!(b.get(cancelling).unwrap().state, ReqState::Cancelled);
    assert_eq!(b.get(timing_out).unwrap().state, ReqState::Open);
    assert_eq!(b.get(timing_out).unwrap().filled, 3);
}
