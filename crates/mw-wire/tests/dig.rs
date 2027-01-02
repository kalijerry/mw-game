//! 挖掘裂纹扩展段（`0xA4`）的往返编码、与其他扩展段组合及拒收边界。
use mw_wire::{
    open, seal, DigMark, FrameStamp, Kind, MotionMode, MotionState, MoveMeta, PathStep, PlayerPath,
    PlayerPose, Presence, Pull, PullRule, DIG_EXT_TAG, MAX_DIG_STAGE, WIRE_VERSION,
};

fn sample_meta() -> MoveMeta {
    MoveMeta {
        stamp: FrameStamp::new("base:overworld", None, 1000, 2),
        motion: MotionState {
            mode: MotionMode::Passive,
            rel_vel: [0.0; 3],
            constraint_active: false,
        },
    }
}

fn sample_path() -> PlayerPath {
    PlayerPath {
        lease: 5,
        turn: 1,
        unsettled: false,
        steps: vec![PathStep {
            sequence: 2,
            age_ms: 0,
            pose: PlayerPose::default(),
        }],
    }
}

#[test]
fn dig_list_round_trips_and_combines_with_other_extensions() {
    let mut reply = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: Vec::new(),
        held: None,
        armor: None,
        why: None,
        dig: None,
        locator: None,
        wardrobe: None,
    };
    let quiet = reply.seal().unwrap();
    let world_dig = DigMark {
        space: None,
        cell: [12, 64, -1_000_000_000_000],
        stage: 5,
    };
    let deck_dig = DigMark {
        space: Some(7),
        cell: [3, 1, 2],
        stage: MAX_DIG_STAGE,
    };
    reply.dig = Some(vec![(7, world_dig), (9, deck_dig)]);
    let framed = reply.seal().unwrap();
    assert!(framed.len() > quiet.len());
    assert_eq!(Presence::open(&framed).unwrap(), reply);

    // 停挖空名单仅占 2 字节（0xA4 + 0）。
    reply.dig = Some(Vec::new());
    let cleared = reply.seal().unwrap();
    assert_eq!(cleared.len(), quiet.len() + 2);
    assert_eq!(Presence::open(&cleared).unwrap(), reply);

    // 与 0xA2（盔甲）、0xA3（拦回原因）和 0xA1（运动元数据）同时存在互不干扰。
    reply.armor = Some(vec![(
        7,
        [None, Some("iron_chestplate".into()), None, None],
    )]);
    reply.why = Some(Pull {
        rule: PullRule::Blocked,
        actual_mm: 500,
        limit_mm: 0,
    });
    reply.dig = Some(vec![(7, world_dig)]);
    let meta = sample_meta();
    let all = reply.seal_with_meta(&meta).unwrap();
    assert_eq!(Presence::open_with_meta(&all).unwrap(), (reply, Some(meta)));
}

#[test]
fn dig_list_rejects_bad_order_stage_and_space_tag() {
    let mut reply = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: Vec::new(),
        held: None,
        armor: None,
        why: None,
        locator: None,
        wardrobe: None,
        dig: Some(vec![
            (
                9,
                DigMark {
                    space: None,
                    cell: [0; 3],
                    stage: 1,
                },
            ),
            (
                7,
                DigMark {
                    space: None,
                    cell: [0; 3],
                    stage: 2,
                },
            ),
        ]),
    };
    assert!(reply.seal().is_err(), "玩家号必须升序");
    reply.dig = Some(vec![(
        7,
        DigMark {
            space: None,
            cell: [0; 3],
            stage: MAX_DIG_STAGE + 1,
        },
    )]);
    assert!(reply.seal().is_err(), "阶段不得超过 9");

    reply.dig = Some(vec![(
        7,
        DigMark {
            space: None,
            cell: [0; 3],
            stage: 3,
        },
    )]);
    let valid = reply.seal().unwrap();
    let mut bad = open(&valid).unwrap().2.to_vec();
    let pos = bad.iter().position(|&b| b == DIG_EXT_TAG).unwrap();
    // 最后一个字节是 stage，改为非法值 10。
    let last = bad.len() - 1;
    bad[last] = 10;
    assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &bad)).is_err());
    // space_tag 改为非法值 2。
    bad[last] = 3;
    bad[pos + 3] = 2;
    assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &bad)).is_err());
}

#[test]
fn path_dig_update_round_trips_with_and_without_meta() {
    let path = sample_path();
    let meta = sample_meta();
    let mark = DigMark {
        space: None,
        cell: [-5, 70, 3_000_000_000],
        stage: 7,
    };

    // 无扩展。
    let plain = path.seal_with_ext(None, None).unwrap();
    assert_eq!(PlayerPath::open(&plain).unwrap(), path);
    assert_eq!(
        PlayerPath::open_with_ext(&plain).unwrap(),
        (path.clone(), None, None)
    );

    // 仅停挖。
    let stop = path.seal_with_ext(None, Some(None)).unwrap();
    assert_eq!(
        PlayerPath::open_with_ext(&stop).unwrap(),
        (path.clone(), None, Some(None))
    );

    // 在挖 + 元数据。
    let both = path.seal_with_ext(Some(&meta), Some(Some(mark))).unwrap();
    assert_eq!(
        PlayerPath::open_with_ext(&both).unwrap(),
        (path.clone(), Some(meta.clone()), Some(Some(mark)))
    );

    // 停挖 + 元数据。
    let stop_meta = path.seal_with_ext(Some(&meta), Some(None)).unwrap();
    assert_eq!(
        PlayerPath::open_with_ext(&stop_meta).unwrap(),
        (path, Some(meta), Some(None))
    );
}
