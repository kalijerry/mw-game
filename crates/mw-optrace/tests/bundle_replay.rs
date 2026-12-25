//! `MWREPLAY` 重放包：往返一致性、v1 `.mwbundle` 兼容、严格有界解码与逐步分歧定位。

use mw_optrace::bundle::replay::{
    compare_steps, decode, embed_into, encode, extract_from, format_report, validate_rel_path,
    ExpectedStep, PresenceStep, ReplayBundle, ReplayError, ReplayStep, SliceFile, SCOPE_NOTE,
};
use mw_optrace::bundle::{self, SnapshotBundle};
use mw_optrace::{Action, Outcome, Reject, ServerOp};
use std::collections::BTreeMap;

fn sample_server_op(op: u64, game_ms: u64) -> ServerOp {
    ServerOp {
        op,
        received_us: 100,
        started_us: 120,
        ended_us: 150,
        game_ms,
        action: Action::Attack,
        outcome: Outcome::NotExecuted,
        cooldown_left_ms: Some(0),
        own: Some([0.5, 1.0, 0.5]),
        target: Some([10.5, 1.0, 0.5]),
        reject: Some(Reject {
            rule: 1, // out_of_reach
            actual: 10_000.0,
            limit: 5_000.0,
            object: 9,
        }),
    }
}

fn sample_replay() -> ReplayBundle {
    let mut domains = BTreeMap::new();
    domains.insert("combat_state".to_owned(), vec![1, 2, 3, 4]);
    ReplayBundle {
        tick_ms: 50,
        player_id: 7,
        spawn: [0, 0, 0],
        packs: vec!["combat".to_owned(), "economy".to_owned()],
        chunks: vec![[0, 0, 0], [-1, 0, 1]],
        files: vec![SliceFile {
            path: "world.txt".to_owned(),
            bytes: b"seed=11\n".to_vec(),
        }],
        steps: vec![ReplayStep {
            game_ms: 5_000,
            op: 1000,
            cmd_bytes: vec![7, 9, 0, 0, 0, 0, 0, 0, 0],
            presence: Some(PresenceStep {
                feet: [0.5, 1.0, 0.5],
                yaw: 0.25,
                pitch: -0.1,
            }),
            expected: Some(ExpectedStep {
                server: sample_server_op(1000, 5_000),
                domains,
            }),
        }],
    }
}

#[test]
fn round_trips_inside_v1_bundle_and_keeps_plain_v1_compatible() {
    let plain = SnapshotBundle::default();
    let plain_bytes = bundle::encode(&plain);
    let plain_back = bundle::decode(&plain_bytes).expect("plain v1 bundle decodes");
    assert_eq!(extract_from(&plain_back), Ok(None));

    let mut with_replay = SnapshotBundle::default();
    let replay = sample_replay();
    embed_into(&mut with_replay, &replay).expect("embed replay");
    let raw = bundle::encode(&with_replay);
    let unpacked = bundle::decode(&raw).expect("v1 bundle with replay decodes");
    let extracted = extract_from(&unpacked)
        .expect("extract ok")
        .expect("replay present");
    assert_eq!(extracted, replay);
}

#[test]
fn rejects_corrupt_traversal_non_finite_non_monotonic_and_oversized_payloads() {
    assert_eq!(decode(b""), Err(ReplayError::Magic));
    assert_eq!(
        decode(b"NOTREPLAY1234567890123456"),
        Err(ReplayError::Magic)
    );

    let valid = encode(&sample_replay()).expect("encode valid");
    let mut bad_ver = valid.clone();
    bad_ver[8] = 9;
    assert_eq!(decode(&bad_ver), Err(ReplayError::Version(9)));

    assert!(matches!(
        decode(&valid[..valid.len() - 1]),
        Err(ReplayError::Corrupt(_))
    ));
    let mut trailing = valid.clone();
    trailing.push(0xAA);
    assert!(matches!(decode(&trailing), Err(ReplayError::Corrupt(_))));

    // 路径穿越、盘符、反斜杠、控制字符、空段全部拒绝。
    for bad in [
        "",
        "/etc/passwd",
        "../secret",
        "a/../b",
        "a/./b",
        "a//b",
        "a\\b",
        "C:/Windows",
        "a\0b",
    ] {
        assert!(validate_rel_path(bad).is_err(), "应拒绝路径 {bad:?}");
    }
    assert!(validate_rel_path("regions/r.0.0.bin").is_ok());

    // 非有限浮点拒绝。
    let mut nan_bundle = sample_replay();
    nan_bundle.steps[0].presence.as_mut().unwrap().feet[0] = f64::NAN;
    assert!(matches!(encode(&nan_bundle), Err(ReplayError::Corrupt(_))));

    // 非单调游戏时间拒绝。
    let mut back_in_time = sample_replay();
    let mut second = back_in_time.steps[0].clone();
    second.op = 1001;
    second.game_ms = 4_000;
    back_in_time.steps.push(second);
    assert!(matches!(
        encode(&back_in_time),
        Err(ReplayError::Corrupt(_))
    ));

    // 超大数量声明不得触发分配或 panic。
    let mut huge = valid[..24].to_vec();
    huge.extend_from_slice(&50u32.to_le_bytes()); // tick_ms
    huge.extend_from_slice(&7u64.to_le_bytes()); // player_id
    huge.extend_from_slice(&[0u8; 24]); // spawn
    huge.extend_from_slice(&u16::MAX.to_le_bytes()); // pack_n
    let len = huge.len() as u64;
    huge[16..24].copy_from_slice(&len.to_le_bytes());
    assert_eq!(decode(&huge), Err(ReplayError::TooLarge));

    // 畸形 UTF-8 玩法包名拒绝。
    let mut bad_utf8 = valid[..24].to_vec();
    bad_utf8.extend_from_slice(&50u32.to_le_bytes()); // tick_ms
    bad_utf8.extend_from_slice(&7u64.to_le_bytes()); // player_id
    bad_utf8.extend_from_slice(&[0u8; 24]); // spawn
    bad_utf8.extend_from_slice(&1u16.to_le_bytes()); // pack_n = 1
    bad_utf8.extend_from_slice(&2u16.to_le_bytes()); // len = 2
    bad_utf8.extend_from_slice(&[0xFF, 0xFE]); // invalid UTF-8
    let len = bad_utf8.len() as u64;
    bad_utf8[16..24].copy_from_slice(&len.to_le_bytes());
    assert!(matches!(decode(&bad_utf8), Err(ReplayError::Corrupt(_))));

    // 重复切片路径拒绝。
    let mut dup = sample_replay();
    dup.files.push(SliceFile {
        path: "world.txt".to_owned(),
        bytes: b"dup".to_vec(),
    });
    assert!(matches!(encode(&dup), Err(ReplayError::Corrupt(_))));
}

#[test]
fn compare_steps_reports_exact_first_divergence_and_scope_note() {
    let replay = sample_replay();
    let actual = sample_server_op(1000, 5_000);

    let ok = compare_steps(&replay.steps, &[actual]);
    assert!(ok.matched);
    assert_eq!(ok.steps_checked, 1);
    assert!(ok.first_diff.is_none());
    assert!(format_report(&ok, None).contains(SCOPE_NOTE));

    let mut tampered = actual;
    tampered.reject.as_mut().unwrap().actual = 10_250.0;
    let diff = compare_steps(&replay.steps, &[tampered]);
    assert!(!diff.matched);
    let first = diff.first_diff.as_ref().expect("first diff");
    assert_eq!(first.step_index, 0);
    assert_eq!(first.op, 1000);
    assert_eq!(first.game_ms, 5_000);
    assert_eq!(first.field, "reject.actual");
    let text = format_report(&diff, Some("状态域：无分歧"));
    assert!(text.contains("reject.actual"));
    assert!(text.contains("10000"));
    assert!(text.contains("10250"));
    assert!(text.contains(SCOPE_NOTE));

    let mut bad_rule = actual;
    bad_rule.reject.as_mut().unwrap().rule = 2; // cooldown
    let diff_rule = compare_steps(&replay.steps, &[bad_rule]);
    assert_eq!(diff_rule.first_diff.unwrap().field, "reject.rule");

    let missing = compare_steps(&replay.steps, &[]);
    assert_eq!(missing.first_diff.unwrap().field, "step_missing");
}
