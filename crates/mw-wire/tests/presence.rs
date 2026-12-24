//! 玩家位姿帧的固定字节样例和拒收条件。
use mw_wire::{
    open, seal, wire_feet, Aboard, Kind, PlayerMove, PlayerPose, Presence, VisiblePlayer,
    WIRE_VERSION,
};
use mw_wire::{Pull, PullRule};

fn bytes(s: &str) -> Vec<u8> {
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
fn fixed_frames_and_invalid_moves() {
    let acquire = bytes("4d5701000b030000006a9f2555");
    assert_eq!(PlayerMove::default().seal().unwrap(), acquire);
    assert_eq!(PlayerMove::open(&acquire).unwrap(), PlayerMove::default());
    let mut mv = PlayerMove {
        lease: 2,
        sequence: 1,
        pose: Some(PlayerPose::default()),
    };
    let frame = mv.seal().unwrap();
    assert_eq!(PlayerMove::open(&frame).unwrap(), mv);
    let mut body = open(&frame).unwrap().2.to_vec();
    for bad in [f64::NAN, f64::INFINITY, f64::MAX, 1.4e11] {
        mv.pose.as_mut().unwrap().feet[0] = bad;
        assert!(mv.seal().is_err());
    }
    // 位置在三个字节的头之后，写成变长整数；超出世界范围的拒收。
    body.splice(3..4, [255, 255, 255, 255, 255, 255, 255, 255, 255, 1]);
    assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &body)).is_err());
    let snapshot = bytes(
        "4d5701000c20020100000000000000000000000000010701410000000000000000000000000028e2bbfe",
    );
    let expected = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: vec![VisiblePlayer {
            id: 7,
            name: "A".into(),
            pose: PlayerPose::default(),
        }],
        held: None,
        armor: None,
        why: None,
    };
    assert_eq!(expected.seal().unwrap(), snapshot);
    assert_eq!(Presence::open(&snapshot).unwrap(), expected);
    assert!(Presence::open(&frame).is_err());
    let body = open(&snapshot).unwrap().2;
    let mut duplicate = body.to_vec();
    duplicate[15] = 2;
    duplicate.pop();
    duplicate.extend(&body[16..]);
    let mut control = body.to_vec();
    control[18] = b'\n';
    let mut trailing = body.to_vec();
    trailing.push(0);
    for bad in [duplicate, control, trailing] {
        assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &bad)).is_err());
    }
}

#[test]
fn riders_carry_the_deck_and_their_place_on_it() {
    let aboard = Aboard {
        space: 300,
        feet: [479.5, 1., 12.25],
        yaw: 1.5,
        pitch: -0.5,
    };
    let mut mv = PlayerMove {
        lease: 2,
        sequence: 1,
        pose: Some(PlayerPose {
            feet: [70., 40., -3.],
            aboard: Some(aboard),
            ..Default::default()
        }),
    };
    let frame = mv.seal().unwrap();
    assert_eq!(PlayerMove::open(&frame).unwrap(), mv);
    let body = open(&frame).unwrap().2.to_vec();
    // 三个字节的头之后是十九字节的主世界位姿（位置四、四、三字节，朝向八字节），再是有没有结构的标记和编号。
    assert_eq!(body[22..25], [1, 0xac, 0x02]);
    let mut tag = body.clone();
    tag[22] = 2;
    let mut far = body.clone();
    far[25..29].copy_from_slice(&f32::NAN.to_le_bytes());
    let cut = body[..body.len() - 1].to_vec();
    for bad in [tag, far, cut] {
        assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &bad)).is_err());
    }
    // 标记字节：低位是结构，方向在其上两位；上行 3、下行 5（都带结构），6 起无效。
    for (lift, byte) in [(mw_wire::LiftDir::Up, 3), (mw_wire::LiftDir::Down, 5)] {
        mv.pose.as_mut().unwrap().lift = Some(lift);
        let frame = mv.seal().unwrap();
        assert_eq!(open(&frame).unwrap().2[22], byte);
        assert_eq!(PlayerMove::open(&frame).unwrap(), mv);
    }
    let mut bad = body.clone();
    bad[22] = 7;
    assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &bad)).is_err());
    // 位 3 表示潜行；单独使用为 0x08，带结构与升降台时叠加，高位非零仍拒收。
    mv.pose.as_mut().unwrap().lift = None;
    mv.pose.as_mut().unwrap().crouching = true;
    let crouched = mv.seal().unwrap();
    assert_eq!(open(&crouched).unwrap().2[22], 0x09);
    assert_eq!(PlayerMove::open(&crouched).unwrap(), mv);
    mv.pose.as_mut().unwrap().lift = Some(mw_wire::LiftDir::Up);
    let both = mv.seal().unwrap();
    assert_eq!(open(&both).unwrap().2[22], 0x0b);
    assert_eq!(PlayerMove::open(&both).unwrap(), mv);
    for invalid_tag in [0x0f, 0x20] {
        let mut bad = body.clone();
        bad[22] = invalid_tag;
        assert!(PlayerMove::open(&seal(WIRE_VERSION, Kind::PlayerMove, &bad)).is_err());
    }
    mv.pose.as_mut().unwrap().aboard.as_mut().unwrap().pitch = 2.;
    assert!(mv.seal().is_err());
}

#[test]
fn a_full_view_of_riders_fits_one_reply() {
    let far = Aboard {
        space: u32::MAX,
        ..Default::default()
    };
    let pose = PlayerPose {
        aboard: Some(far),
        ..Default::default()
    };
    let players = (1..=mw_wire::MAX_VISIBLE_PLAYERS as u64)
        .map(|n| VisiblePlayer {
            id: u64::MAX - 1000 + n,
            name: "n".repeat(64),
            pose,
        })
        .collect();
    let full = Presence {
        lease: u64::MAX,
        sequence: u64::MAX,
        turn: 0,
        pose,
        players,
        held: None,
        armor: None,
        why: None,
    };
    let frame = full.seal().unwrap();
    assert!(frame.len() <= 32 << 10, "{}", frame.len());
    assert_eq!(Presence::open(&frame).unwrap(), full);
    let longest = PlayerMove {
        lease: u64::MAX,
        sequence: u64::MAX,
        pose: Some(pose),
    };
    assert!(longest.seal().unwrap().len() < 97);
}

#[test]
fn held_items_ride_along_only_when_told() {
    let mut reply = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: Vec::new(),
        held: None,
        armor: None,
        why: None,
    };
    let quiet = reply.seal().unwrap();
    reply.held = Some(vec![(7, "tool_pickaxe".into()), (9, "stone".into())]);
    let told = reply.seal().unwrap();
    assert_eq!(Presence::open(&told).unwrap(), reply);
    assert!(told.len() < quiet.len() + 32);
    reply.held = Some(vec![(9, "stone".into()), (7, "stone".into())]);
    assert!(reply.seal().is_err(), "号要升序");
}

#[test]
fn worn_armor_uses_optional_ext_and_validates_entries() {
    let mut reply = Presence {
        lease: 2,
        sequence: 1,
        turn: 0,
        pose: PlayerPose::default(),
        players: Vec::new(),
        held: None,
        armor: None,
        why: None,
    };
    let quiet = reply.seal().unwrap();
    reply.armor = Some(vec![
        (7, [None, Some("iron_chestplate".into()), None, None]),
        (
            9,
            [
                Some("copper_helmet".into()),
                None,
                None,
                Some("heavy_iron_boots".into()),
            ],
        ),
    ]);
    let told = reply.seal().unwrap();
    assert_eq!(Presence::open(&told).unwrap(), reply);
    assert_eq!(
        Presence::open_with_meta(&told).unwrap(),
        (reply.clone(), None)
    );
    assert!(told.len() > quiet.len());
    // 脱光全部盔甲发空名单（仅 0xA2 + 0）。
    reply.armor = Some(Vec::new());
    let cleared = reply.seal().unwrap();
    assert_eq!(cleared.len(), quiet.len() + 2);
    assert_eq!(Presence::open(&cleared).unwrap(), reply);
    // 拒收乱序、全空掩码与非法高位掩码。
    reply.armor = Some(vec![
        (9, [None, Some("iron_chestplate".into()), None, None]),
        (7, [Some("iron_helmet".into()), None, None, None]),
    ]);
    assert!(reply.seal().is_err());
    reply.armor = Some(vec![(7, [None, None, None, None])]);
    assert!(reply.seal().is_err());
    let mut bad = open(&cleared).unwrap().2.to_vec();
    let tag_pos = bad
        .iter()
        .position(|&b| b == mw_wire::ARMOR_EXT_TAG)
        .unwrap();
    bad[tag_pos + 1] = 1;
    bad.extend([7, 0x10]);
    assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &bad)).is_err());
}

#[test]
fn places_stay_exact_and_small_at_the_edge_of_the_world() {
    for origin in [0., 1e11, -1e11] {
        let feet = [origin + 0.3, 71.62, -origin - 12.7];
        let at = wire_feet(feet);
        for (a, b) in at.into_iter().zip(feet) {
            assert!((a - b).abs() <= 1. / 65_536., "{a} {b}");
        }
        assert_eq!(wire_feet(at), at, "取整过的值不再变");
        let pose = PlayerPose {
            feet: at,
            ..Default::default()
        };
        let near = PlayerPose {
            feet: wire_feet([feet[0] + 100., feet[1], feet[2] - 100.]),
            ..Default::default()
        };
        let mut seen = Presence {
            lease: 2,
            sequence: 1,
            turn: 0,
            pose,
            players: Vec::new(),
            held: None,
            armor: None,
            why: None,
        };
        let alone = seen.seal().unwrap().len();
        seen.players.push(VisiblePlayer {
            id: 7,
            name: "A".into(),
            pose: near,
        });
        let frame = seen.seal().unwrap();
        assert_eq!(Presence::open(&frame).unwrap(), seen);
        // 附近的人只写和自己的差，占多少字节和离原点多远无关。
        assert!(frame.len() - alone <= 3 + 9 + 9, "{}", frame.len() - alone);
    }
}

#[test]
fn why_a_walk_was_pulled_back_survives_the_trip() {
    let pulled = Presence {
        lease: 2,
        sequence: 1,
        turn: 3,
        pose: PlayerPose::default(),
        players: Vec::new(),
        held: None,
        armor: None,
        why: Some(Pull {
            rule: PullRule::TooFast,
            actual_mm: 9_000,
            limit_mm: 7_700,
        }),
    };
    assert_eq!(Presence::open(&pulled.seal().unwrap()).unwrap(), pulled);
}
