//! `MWA2` 编解码测试：往返、截断、超限、重复区块。

use super::codec::*;
use super::decode::*;
use super::msg::*;
use crate::sync::{PartEvent, PartPose, PartTracked};
use mw_wire::WireActorDelta as D;
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: -1, y: 2, z: 3 };
const B: ChunkPos = ChunkPos { x: 4, y: 0, z: -5 };

fn ev(seq: u64, delta: D) -> PartEvent {
    PartEvent {
        chunk: A,
        seq,
        res: 7,
        delta,
    }
}
fn sample() -> Vec<ChunkReply> {
    let pose = PartPose {
        pos_mm: [1, -2, 3],
        vel_mm_s: [4, 5, -6],
        yaw_mdeg: 90,
    };
    vec![
        ChunkReply {
            chunk: A,
            status: Status::Partial,
            payload: Some(Payload::Frames {
                sub_epoch: 2,
                stream_epoch: 3,
                frames: vec![(
                    5,
                    vec![
                        ev(
                            10,
                            D::Spawned {
                                id: 1,
                                kind_slot: 9,
                                pos_mm: [1, -2, 3],
                                vel_mm_s: [4, 5, -6],
                                yaw_mdeg: 90,
                            },
                        ),
                        ev(
                            11,
                            D::Moved {
                                id: 1,
                                pos_mm: [2, 2, 2],
                                vel_mm_s: [0; 3],
                                yaw_mdeg: 1,
                            },
                        ),
                        ev(12, D::Removed { id: 1 }),
                    ],
                )],
            }),
        },
        ChunkReply {
            chunk: B,
            status: Status::Complete,
            payload: Some(Payload::Snapshot {
                sub_epoch: 1,
                stream_epoch: 2,
                rev: 3,
                snapshot: 4,
                offset: 0,
                next: NO_NEXT,
                entities: vec![(
                    8,
                    PartTracked {
                        chunk: B,
                        res: 1,
                        seq: 2,
                        kind_slot: 3,
                        pose,
                    },
                )],
            }),
        },
    ]
}

#[test]
fn reply_round_trips_with_exact_sizes() {
    let raw = encode_reply(&sample());
    let back = decode_reply(&raw, &[A, B]).unwrap();
    assert_eq!(back, sample());
    // 一个出生事件占 MAX_EVENT_BYTES，一个实体占 ENTITY_BYTES。
    let mut one = Vec::new();
    encode_chunk(
        &mut one,
        &ChunkReply {
            chunk: B,
            status: Status::Complete,
            payload: Some(Payload::Snapshot {
                sub_epoch: 0,
                stream_epoch: 0,
                rev: 0,
                snapshot: 0,
                offset: 0,
                next: NO_NEXT,
                entities: vec![],
            }),
        },
    );
    let mut with = one.clone();
    with.clear();
    let e = sample();
    let Some(Payload::Snapshot { entities, .. }) = &e[1].payload else {
        panic!()
    };
    encode_chunk(
        &mut with,
        &ChunkReply {
            chunk: B,
            status: Status::Complete,
            payload: Some(Payload::Snapshot {
                sub_epoch: 0,
                stream_epoch: 0,
                rev: 0,
                snapshot: 0,
                offset: 0,
                next: NO_NEXT,
                entities: entities.clone(),
            }),
        },
    );
    assert_eq!(with.len() - one.len(), ENTITY_BYTES);
}

#[test]
fn every_truncation_of_a_reply_is_rejected() {
    let raw = encode_reply(&sample());
    for cut in 0..raw.len() {
        assert!(decode_reply(&raw[..cut], &[A, B]).is_err(), "cut {cut}");
    }
    let mut extra = raw.clone();
    extra.push(0);
    assert!(decode_reply(&extra, &[A, B]).is_err(), "多余字节");
}

#[test]
fn reply_must_match_the_requested_chunks_exactly() {
    let raw = encode_reply(&sample());
    assert!(decode_reply(&raw, &[B, A]).is_err(), "顺序不同");
    assert!(decode_reply(&raw, &[A]).is_err(), "少请求");
    assert!(decode_reply(&raw, &[A, B, A]).is_err(), "多请求");
}

#[test]
fn hostile_counts_cannot_force_allocation() {
    // 声明 65535 帧、没有后续字节。
    let mut raw = 1u16.to_le_bytes().to_vec();
    for v in [A.x, A.y, A.z] {
        raw.extend(v.to_le_bytes());
    }
    raw.push(0); // Complete
    raw.push(1); // Frames
    raw.extend([0u8; 16]);
    raw.extend(u16::MAX.to_le_bytes());
    assert!(decode_reply(&raw, &[A]).is_err());
    // 声明 2^32-1 个实体。
    let mut snap = 1u16.to_le_bytes().to_vec();
    for v in [A.x, A.y, A.z] {
        snap.extend(v.to_le_bytes());
    }
    snap.push(0);
    snap.push(2);
    snap.extend([0u8; 32 + 4 + 4]);
    snap.extend(u32::MAX.to_le_bytes());
    assert!(decode_reply(&snap, &[A]).is_err());
    // 整条回复超过总预算。
    assert!(decode_reply(&vec![0u8; MAX_REPLY_BYTES + 1], &[]).is_err());
}

#[test]
fn request_round_trips_and_rejects_duplicates_and_oversize() {
    let items = vec![
        Item {
            chunk: A,
            sub_epoch: 1,
            stream_epoch: 2,
            rev: 3,
            snapshot: 4,
            offset: 5,
        },
        Item::new(B),
    ];
    let raw = encode_request(&[7; 32], &items);
    assert_eq!(&raw[..4], REQUEST);
    assert_eq!(&raw[4..36], &[7u8; 32]);
    let back = decode_request_items(&raw[36..], 64).unwrap();
    assert_eq!(back, items);
    assert!(
        decode_request_items(&raw[36..], 1).is_err(),
        "超过服务端上限"
    );
    let dup = encode_request(&[0; 32], &[Item::new(A), Item::new(A)]);
    assert!(decode_request_items(&dup[36..], 64).is_err(), "重复区块");
    for cut in 0..raw.len() - 36 {
        assert!(
            decode_request_items(&raw[36..36 + cut], 64).is_err(),
            "cut {cut}"
        );
    }
    let mut bad = raw[36..].to_vec();
    bad.push(0);
    assert!(decode_request_items(&bad, 64).is_err(), "多余字节");
}
