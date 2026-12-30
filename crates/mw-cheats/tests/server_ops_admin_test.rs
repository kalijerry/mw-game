use mw_cheats::server_ops::{
    authenticate_and_validate, decode_request, decode_response, encode_request, encode_response,
    AdminAction, AdminError, AdminRequest, AdminResponse, AdminResponseStatus, AdminToken,
    ADMIN_CODEC_VERSION, MAX_ADMIN_TOKEN_LEN, MAX_BACKUP_LABEL_BYTES, MAX_BROADCAST_BYTES,
    MAX_DETAIL_BYTES, MAX_PLAYER_ID_BYTES, MIN_ADMIN_TOKEN_LEN,
};

#[test]
fn admin_token_validation_and_redacted_debug() {
    let short = "a".repeat(MIN_ADMIN_TOKEN_LEN - 1);
    assert_eq!(AdminToken::new(&short), Err(AdminError::InvalidToken));

    let too_long = "b".repeat(MAX_ADMIN_TOKEN_LEN + 1);
    assert_eq!(AdminToken::new(&too_long), Err(AdminError::InvalidToken));

    assert_eq!(
        AdminToken::new("has space inside token"),
        Err(AdminError::InvalidToken)
    );
    assert_eq!(
        AdminToken::new("non-ascii-令牌-123456"),
        Err(AdminError::InvalidToken)
    );

    let secret = "ops_tok_0123456789abcdef";
    let token = AdminToken::new(secret).expect("valid token");
    assert!(token.verify(secret));
    assert!(!token.verify("ops_tok_0123456789abcdee"));
    assert!(!token.verify("ops_tok_0123456789abcdef0"));

    let dbg = format!("{token:?}");
    assert!(!dbg.contains(secret));
    assert!(dbg.contains("<redacted>"));
}

#[test]
fn authenticate_and_validate_enforces_auth_then_fields() {
    let secret = "ops_tok_fedcba9876543210";
    let token = AdminToken::new(secret).expect("valid token");

    let bad_req = AdminRequest {
        request_id: 1,
        issued_tick: 100,
        action: AdminAction::SetRulesVersion { version: 0 },
    };
    assert_eq!(
        authenticate_and_validate(&token, "wrong_token_000000", &bad_req),
        Err(AdminError::Unauthorized)
    );
    assert_eq!(
        authenticate_and_validate(&token, secret, &bad_req),
        Err(AdminError::InvalidVersion)
    );

    let empty_broadcast = AdminRequest {
        request_id: 2,
        issued_tick: 101,
        action: AdminAction::Broadcast {
            message: "   ".to_string(),
        },
    };
    assert_eq!(
        authenticate_and_validate(&token, secret, &empty_broadcast),
        Err(AdminError::EmptyField("message"))
    );

    let control_char = AdminRequest {
        request_id: 3,
        issued_tick: 102,
        action: AdminAction::Kick {
            player_id: "p1\np2".to_string(),
            reason: "spam".to_string(),
        },
    };
    assert_eq!(
        authenticate_and_validate(&token, secret, &control_char),
        Err(AdminError::ControlChar("player_id"))
    );

    let too_long_label = AdminRequest {
        request_id: 4,
        issued_tick: 103,
        action: AdminAction::TriggerBackup {
            label: "x".repeat(MAX_BACKUP_LABEL_BYTES + 1),
        },
    };
    assert_eq!(
        authenticate_and_validate(&token, secret, &too_long_label),
        Err(AdminError::FieldTooLong {
            field: "label",
            max: MAX_BACKUP_LABEL_BYTES,
        })
    );

    let valid = AdminRequest {
        request_id: 5,
        issued_tick: 104,
        action: AdminAction::Broadcast {
            message: "停机维护将于 10 分钟后开始".to_string(),
        },
    };
    assert_eq!(authenticate_and_validate(&token, secret, &valid), Ok(()));
}

#[test]
fn codec_roundtrip_all_request_variants() {
    let samples = vec![
        AdminRequest {
            request_id: 10,
            issued_tick: 1000,
            action: AdminAction::QueryStatus,
        },
        AdminRequest {
            request_id: 11,
            issued_tick: 1001,
            action: AdminAction::Broadcast {
                message: "今晚 20:00 社区集结".to_string(),
            },
        },
        AdminRequest {
            request_id: 12,
            issued_tick: 1002,
            action: AdminAction::SetRulesVersion { version: 3 },
        },
        AdminRequest {
            request_id: 13,
            issued_tick: 1003,
            action: AdminAction::Kick {
                player_id: "player_alpha".to_string(),
                reason: String::new(),
            },
        },
        AdminRequest {
            request_id: 14,
            issued_tick: 1004,
            action: AdminAction::Ban {
                player_id: "player_beta".to_string(),
                reason: "恶意破坏公共建筑".to_string(),
                duration_ticks: Some(72_000),
            },
        },
        AdminRequest {
            request_id: 15,
            issued_tick: 1005,
            action: AdminAction::Ban {
                player_id: "player_gamma".to_string(),
                reason: "重复违规".to_string(),
                duration_ticks: None,
            },
        },
        AdminRequest {
            request_id: 16,
            issued_tick: 1006,
            action: AdminAction::TriggerBackup {
                label: "nightly_01".to_string(),
            },
        },
    ];

    for req in samples {
        let encoded = encode_request(&req).expect("encode request");
        assert_eq!(encoded[0], ADMIN_CODEC_VERSION);
        let decoded = decode_request(&encoded).expect("decode request");
        assert_eq!(decoded, req);
    }
}

#[test]
fn codec_roundtrip_all_response_statuses() {
    let statuses = [
        AdminResponseStatus::Ok,
        AdminResponseStatus::Unauthorized,
        AdminResponseStatus::BadRequest,
        AdminResponseStatus::Conflict,
        AdminResponseStatus::InternalError,
    ];
    for (idx, status) in statuses.into_iter().enumerate() {
        let resp = AdminResponse {
            request_id: idx as u64 + 1,
            status,
            detail: format!("status-{idx}"),
        };
        let encoded = encode_response(&resp).expect("encode response");
        let decoded = decode_response(&encoded).expect("decode response");
        assert_eq!(decoded, resp);
    }

    let overlong = AdminResponse {
        request_id: 99,
        status: AdminResponseStatus::Ok,
        detail: "d".repeat(MAX_DETAIL_BYTES + 1),
    };
    assert!(encode_response(&overlong).is_err());
}

#[test]
fn codec_rejects_malformed_frames() {
    let req = AdminRequest {
        request_id: 42,
        issued_tick: 500,
        action: AdminAction::QueryStatus,
    };
    let mut encoded = encode_request(&req).expect("encode");

    // 截断帧
    assert!(decode_request(&encoded[..encoded.len() - 1]).is_err());

    // 尾随字节
    encoded.push(0x00);
    assert!(decode_request(&encoded).is_err());
    encoded.pop();

    // 不支持的协议版本
    let mut bad_ver = encoded.clone();
    bad_ver[0] = ADMIN_CODEC_VERSION + 1;
    assert_eq!(
        decode_request(&bad_ver),
        Err(AdminError::CodecError("unsupported version"))
    );

    // 未知操作码
    let mut bad_op = encoded;
    let last = bad_op.len() - 1;
    bad_op[last] = 0xff;
    assert_eq!(
        decode_request(&bad_op),
        Err(AdminError::CodecError("unknown action opcode"))
    );

    // 超限字符串长度
    let mut over_len = Vec::new();
    over_len.push(ADMIN_CODEC_VERSION);
    over_len.extend_from_slice(&1u64.to_be_bytes());
    over_len.extend_from_slice(&2u64.to_be_bytes());
    over_len.push(2u8); // Broadcast
    over_len.extend_from_slice(&(MAX_BROADCAST_BYTES as u32 + 1).to_be_bytes());
    assert_eq!(
        decode_request(&over_len),
        Err(AdminError::CodecError("string exceeds limit"))
    );

    // 非法 UTF-8
    let mut bad_utf8 = Vec::new();
    bad_utf8.push(ADMIN_CODEC_VERSION);
    bad_utf8.extend_from_slice(&1u64.to_be_bytes());
    bad_utf8.extend_from_slice(&2u64.to_be_bytes());
    bad_utf8.push(4u8); // Kick
    bad_utf8.extend_from_slice(&2u32.to_be_bytes());
    bad_utf8.extend_from_slice(&[0xff, 0xfe]);
    bad_utf8.extend_from_slice(&0u32.to_be_bytes());
    assert_eq!(
        decode_request(&bad_utf8),
        Err(AdminError::CodecError("invalid utf8"))
    );

    // player_id 超限编码拒绝
    let over_player = AdminRequest {
        request_id: 1,
        issued_tick: 1,
        action: AdminAction::Kick {
            player_id: "p".repeat(MAX_PLAYER_ID_BYTES + 1),
            reason: String::new(),
        },
    };
    assert!(encode_request(&over_player).is_err());
}
