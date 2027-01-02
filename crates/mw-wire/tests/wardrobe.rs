//! 造型同步线框编解码、尺寸上限与非法输入拒收测试。
use mw_wire::{
    open, seal, FrameStamp, Kind, LocatorState, MotionMode, MotionState, MoveMeta, OutfitRef,
    PlayerPose, Presence, WardrobeChoice, WardrobeEvent, WardrobeSnapshot, WireError, BUILTIN_PACK,
    BUILTIN_VERSION, MAX_WARDROBE_EVENT_BYTES, MAX_WARDROBE_REQ_BYTES, WARDROBE_EXT_TAG,
    WARDROBE_VERSION, WIRE_VERSION,
};

fn custom_look() -> OutfitRef {
    OutfitRef {
        pack: "field_kit".into(),
        id: "trail".into(),
        version: "1.0.0".into(),
    }
}

fn base_presence() -> Presence {
    Presence {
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
    }
}

#[test]
fn choice_and_event_roundtrip_and_zero_overhead_when_absent() {
    for look in [
        None,
        Some(custom_look()),
        Some(OutfitRef {
            pack: BUILTIN_PACK.into(),
            id: "ranger".into(),
            version: BUILTIN_VERSION.into(),
        }),
    ] {
        let choice = WardrobeChoice::new(look.clone());
        let encoded = choice.encode().unwrap();
        assert!(encoded.len() <= MAX_WARDROBE_REQ_BYTES);
        assert_eq!(WardrobeChoice::decode(&encoded).unwrap(), choice);

        let event = WardrobeEvent {
            version: WARDROBE_VERSION,
            player: 17,
            join: 8,
            seq: 1,
            look,
        };
        let ev_bytes = event.encode().unwrap();
        assert!(ev_bytes.len() <= MAX_WARDROBE_EVENT_BYTES);
        assert_eq!(WardrobeEvent::decode(&ev_bytes).unwrap(), event);
    }

    let snap = WardrobeSnapshot {
        full: true,
        entries: vec![
            WardrobeEvent {
                version: WARDROBE_VERSION,
                player: 17,
                join: 8,
                seq: 1,
                look: Some(custom_look()),
            },
            WardrobeEvent {
                version: WARDROBE_VERSION,
                player: 23,
                join: 3,
                seq: 0,
                look: None,
            },
        ],
    };
    let snap_bytes = snap.encode_snapshot().unwrap();
    assert_eq!(
        WardrobeSnapshot::decode_snapshot(&snap_bytes).unwrap(),
        snap
    );

    let mut reply = base_presence();
    let quiet = reply.seal().unwrap();
    assert!(!open(&quiet).unwrap().2.contains(&WARDROBE_EXT_TAG));

    reply.locator = Some(LocatorState {
        enabled: true,
        hidden: vec![17],
    });
    reply.wardrobe = Some(snap);
    let meta = MoveMeta {
        stamp: FrameStamp::new("base:overworld", None, 1000, 1),
        motion: MotionState {
            mode: MotionMode::Passive,
            rel_vel: [0.0; 3],
            constraint_active: false,
        },
    };
    let framed = reply.seal_with_meta(&meta).unwrap();
    assert_eq!(
        Presence::open_with_meta(&framed).unwrap(),
        (reply, Some(meta))
    );
}

#[test]
fn rejects_bad_ids_reserved_names_bounds_and_trailing_fields() {
    let valid = WardrobeChoice::new(Some(custom_look())).encode().unwrap();
    let mut forged = valid.clone();
    forged.push(23);
    assert_eq!(WardrobeChoice::decode(&forged), Err(WireError::BadRun));

    let oversized = vec![1u8; MAX_WARDROBE_REQ_BYTES + 1];
    assert_eq!(
        WardrobeChoice::decode(&oversized),
        Err(WireError::TooLarge(MAX_WARDROBE_REQ_BYTES + 1))
    );
    assert_eq!(WardrobeChoice::decode(&[]), Err(WireError::Truncated));

    let mut bad_ver = valid;
    bad_ver[0] = 2;
    assert_eq!(WardrobeChoice::decode(&bad_ver), Err(WireError::BadRun));

    for bad in [
        OutfitRef {
            pack: "field_kit".into(),
            id: "../trail".into(),
            version: "1.0.0".into(),
        },
        OutfitRef {
            pack: "https://invalid".into(),
            id: "trail".into(),
            version: "1.0.0".into(),
        },
        OutfitRef {
            pack: "Upper".into(),
            id: "trail".into(),
            version: "1.0.0".into(),
        },
        OutfitRef {
            pack: "builtin".into(),
            id: "custom_look".into(),
            version: "1".into(),
        },
        OutfitRef {
            pack: "builtin".into(),
            id: "smith".into(),
            version: "2".into(),
        },
        OutfitRef {
            pack: "field_kit".into(),
            id: "ranger".into(),
            version: "1.0.0".into(),
        },
        OutfitRef {
            pack: "field_kit".into(),
            id: "trail".into(),
            version: ".1.0.0".into(),
        },
        OutfitRef {
            pack: "a".repeat(49),
            id: "trail".into(),
            version: "1.0.0".into(),
        },
    ] {
        assert!(WardrobeChoice::new(Some(bad)).encode().is_err());
    }

    let bad_ev = WardrobeEvent {
        version: WARDROBE_VERSION,
        player: 0,
        join: 1,
        seq: 0,
        look: None,
    };
    assert!(bad_ev.encode().is_err());
    let zero_join = WardrobeEvent {
        player: 1,
        join: 0,
        ..bad_ev
    };
    assert!(zero_join.encode().is_err());
    let over_ev = vec![1u8; MAX_WARDROBE_EVENT_BYTES + 1];
    assert_eq!(
        WardrobeEvent::decode(&over_ev),
        Err(WireError::TooLarge(MAX_WARDROBE_EVENT_BYTES + 1))
    );

    let bad_order = WardrobeSnapshot {
        full: true,
        entries: vec![
            WardrobeEvent {
                version: WARDROBE_VERSION,
                player: 23,
                join: 1,
                seq: 0,
                look: None,
            },
            WardrobeEvent {
                version: WARDROBE_VERSION,
                player: 17,
                join: 1,
                seq: 0,
                look: None,
            },
        ],
    };
    assert!(bad_order.encode_snapshot().is_err());

    let mut reply = base_presence();
    let mut body = open(&reply.seal().unwrap()).unwrap().2.to_vec();
    body.extend([WARDROBE_EXT_TAG, 2, 0]);
    assert!(Presence::open(&seal(WIRE_VERSION, Kind::Presence, &body)).is_err());
    reply.wardrobe = Some(WardrobeSnapshot {
        full: true,
        entries: Vec::new(),
    });
    assert_eq!(Presence::open(&reply.seal().unwrap()).unwrap(), reply);
}
