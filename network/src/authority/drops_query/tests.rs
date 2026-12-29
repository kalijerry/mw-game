//! `MWD2` 线协议往返、远坐标精度、条件字段与非法帧拒绝测试。

use super::*;
use mw_coord::Coord;
use mw_mod_drops::{FLAG_BOUNCED, FLAG_IN_FLUID, FLAG_MERGED, FLAG_ON_GROUND, FLAG_SLEEPING};

#[test]
fn wire_round_trip_far_coords_flags_events_and_rejections() {
    let ticket = [9u8; 32];
    let ask = DropAsk {
        last_rev: 123,
        last_event_seq: 45,
        want_full: true,
    };
    let raw_ask = ask.encode(&ticket);
    assert_eq!(raw_ask.len(), DROP_ASK_LEN);
    assert_eq!(&raw_ask[..4], DROPS_REQUEST);
    let body: &[u8; 17] = raw_ask[36..53].try_into().unwrap();
    assert_eq!(DropAsk::decode_body(body).unwrap(), ask);
    let mut bad_ask = *body;
    bad_ask[16] = 2;
    assert!(DropAsk::decode_body(&bad_ask).is_err());

    let unchanged = DropFrame {
        viewer_id: 7,
        dim: "base:overworld".into(),
        now_ms: 5_000,
        rev: 12,
        event_seq: 3,
        full: false,
        active_moving: false,
        unchanged: true,
        ..DropFrame::default()
    };
    let unchanged_bytes = unchanged.encode().unwrap();
    assert!(unchanged_bytes.len() <= 24, "len={}", unchanged_bytes.len());
    assert_eq!(DropFrame::decode(&unchanged_bytes).unwrap(), unchanged);

    let far: Coord = 99_999_000_000_000;
    let flags = FLAG_ON_GROUND
        | FLAG_IN_FLUID
        | FLAG_BOUNCED
        | FLAG_SLEEPING
        | FLAG_MERGED
        | DROP_FLAG_HAS_SPACE
        | DROP_FLAG_HAS_IMPACT;
    let frame = DropFrame {
        viewer_id: 42,
        dim: "base:overworld".into(),
        now_ms: 9_000,
        rev: 8,
        event_seq: 5,
        full: true,
        active_moving: true,
        unchanged: false,
        items: vec!["base:iron".into(), "base:copper".into()],
        upserts: vec![DropFeedEntry {
            id: 101,
            item_slot: 1,
            count: 64,
            pos_mm: [-far, 64_000, far],
            vel_mm_s: [-1234, 5678, -9],
            age_ms: 1500,
            flags,
            impact_mm_s: Some(3456),
            space: Some(DropSpaceRef {
                space_id: 3,
                frame: "space:3".into(),
                local_pos_mm: [1200, -500, 3400],
            }),
        }],
        removed: vec![9, 10],
        events: vec![
            DropFeedEvent::Collected {
                seq: 4,
                drop_id: 88,
                collector_id: 42,
                from_pos_mm: [far, 0, -far],
                space_id: Some(3),
                item_slot: 0,
                count: 5,
            },
            DropFeedEvent::Merged {
                seq: 5,
                survivor_id: 101,
                absorbed_id: 102,
                pos_mm: [1000, 2000, 3000],
                space_id: None,
            },
        ],
    };
    let encoded = frame.encode().unwrap();
    assert_eq!(DropFrame::decode(&encoded).unwrap(), frame);
    assert!(DropFrame::decode(&encoded[..encoded.len() - 1]).is_err());
    let mut trailing = encoded.clone();
    trailing.push(0);
    assert!(DropFrame::decode(&trailing).is_err());

    let mut bad_entry = frame.clone();
    bad_entry.upserts[0].flags |= 0x80;
    assert!(bad_entry.encode().is_err());
    let mut bad_impact = frame.clone();
    bad_impact.upserts[0].impact_mm_s = None;
    assert!(bad_impact.encode().is_err());
    let mut bad_space = frame.clone();
    bad_space.upserts[0].space = None;
    assert!(bad_space.encode().is_err());
    let mut bad_slot = frame;
    bad_slot.upserts[0].item_slot = 9;
    assert!(bad_slot.encode().is_err());
    assert!(DropFrame::decode(&[0x08, 1, 1, b'a', 0, 0, 0]).is_err());
    assert!(DropFrame::decode(&vec![0u8; MAX_DROP_FRAME + 1]).is_err());
}
