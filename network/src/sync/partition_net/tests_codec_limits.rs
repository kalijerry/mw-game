//! `MWA3` 编解码测试（续）：名称表上限、请求格式与传输上限。

use super::codec::*;
use super::decode::*;
use super::msg::*;
use super::tests_codec::one;
use crate::sync::{PartPose, PartTracked};
use mw_coord::coord;
use mw_world::{ChunkPos, Coord};
const A: ChunkPos = ChunkPos { x: -1, y: 2, z: 3 };
const B: ChunkPos = ChunkPos { x: 4, y: 0, z: -5 };

#[test]
fn table_names_are_bounded() {
    let mut r = one(Status::Deferred, None);
    r.table_len = 400;
    r.table = TableUpdate {
        base_len: 0,
        names: vec![String::new()],
    };
    assert!(decode_reply(&encode_reply(&r), &[A]).is_err(), "空名");
    r.table = TableUpdate {
        base_len: 0,
        names: vec!["x".repeat(MAX_NAME_BYTES + 1)],
    };
    assert!(decode_reply(&encode_reply(&r), &[A]).is_err(), "名称过长");
    r.table = TableUpdate {
        base_len: 0,
        names: (0..400).map(|i| format!("{i:0>200}")).collect(),
    };
    assert!(
        decode_reply(&encode_reply(&r), &[A]).is_err(),
        "名称表超过一次回复的预算"
    );
}

#[test]
fn request_round_trips_and_rejects_duplicates_oversize_and_truncation() {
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
    let raw = encode_request(&[7; 32], 9, &items);
    assert_eq!(&raw[..4], REQUEST);
    assert_eq!(&raw[4..36], &[7u8; 32]);
    let (have, back) = decode_request(&raw[36..], 64).unwrap();
    assert_eq!((have, back), (9, items));
    assert!(decode_request(&raw[36..], 1).is_err(), "超过服务端上限");
    let dup = encode_request(&[0; 32], 0, &[Item::new(A), Item::new(A)]);
    assert!(decode_request(&dup[36..], 64).is_err(), "重复区块");
    for cut in 0..raw.len() - 36 {
        assert!(decode_request(&raw[36..36 + cut], 64).is_err(), "cut {cut}");
    }
    let mut bad = raw[36..].to_vec();
    bad.push(0);
    assert!(decode_request(&bad, 64).is_err(), "多余字节");
}

#[test]
fn max_request_fits_the_transport_limit() {
    let items: Vec<Item> = (0..MAX_REQUEST_CHUNKS as i32)
        .map(|x| {
            Item::new(ChunkPos {
                x: coord(x),
                y: 0,
                z: 0,
            })
        })
        .collect();
    let raw = encode_request(&[0; 32], 0, &items);
    assert!(
        raw.len() <= crate::limits::MAX_REQUEST,
        "{} 字节",
        raw.len()
    );
    assert!(decode_request(&raw[36..], MAX_REQUEST_CHUNKS).is_ok());
}

#[test]
fn response_sequence_table_progress_and_revocation_are_explicit() {
    let mut r = one(Status::NoAccess, Some(Payload::Revoked { through: 8 }));
    let data = encode_reply(&r);
    assert_eq!(decode_reply(&data, &[A]).unwrap(), r);
    assert_eq!(
        data.len(),
        REPLY_HEAD + table_bytes(&r.table) + RECORD_RESERVE
    );
    assert!(decode_reply(&data[..data.len() - 1], &[A]).is_err());
    r.server_seq = 0;
    assert!(decode_reply(&encode_reply(&r), &[A]).is_err());
    r.server_seq = 1;
    r.table_len = 1;
    assert!(
        decode_reply(&encode_reply(&r), &[A]).is_err(),
        "非末页没有进展"
    );
    r.table.names.push("base:a".into());
    r.table_len = 0;
    assert!(
        decode_reply(&encode_reply(&r), &[A]).is_err(),
        "页尾超过总长度"
    );
}

/// 位置按离区块原点的偏移发送：坐标范围两端的生物读回来不差一毫米，字节数和原点附近一样。
#[test]
fn far_actors_keep_every_millimetre_and_cost_no_extra_bytes() {
    let reply = |chunk: ChunkPos, pos_mm: [Coord; 3]| {
        let pose = PartPose {
            pos_mm,
            vel_mm_s: [1, 2, 3],
            yaw_mdeg: 4,
        };
        let who = PartTracked {
            chunk,
            res: 1,
            seq: 2,
            kind_slot: 0,
            pose,
        };
        let page = Payload::Snapshot {
            sub_epoch: 1,
            stream_epoch: 2,
            rev: 3,
            snapshot: 4,
            offset: 0,
            next: NO_NEXT,
            entities: vec![(5, who)],
        };
        let mut r = one(Status::Complete, Some(page));
        r.chunks[0].chunk = chunk;
        r
    };
    let near = encode_reply(&reply(B, [64_001, 15_999, -65_000])).len();
    // 32 位时到约 214 万格，64 位时是 999 亿格。
    let end: i64 = if mw_world::WIDE {
        99_900_000_000_000
    } else {
        2_147_000_000
    };
    for x in [end + 1, -end - 1] {
        let pos_mm = [x as Coord, 7, -x as Coord];
        let chunk = crate::coords::chunk_of_mm(pos_mm);
        let sent = reply(chunk, pos_mm);
        let raw = encode_reply(&sent);
        assert_eq!(raw.len(), near);
        assert_eq!(decode_reply(&raw, &[chunk]).unwrap(), sent);
        assert!(decode_reply(&raw, &[A]).is_err(), "别的区块的回复");
    }
    // 对端报的区块远到毫米坐标装不下：拒绝，不回绕。
    let edge = ChunkPos::new(Coord::MAX, 0, 0);
    let mut raw = encode_reply(&reply(B, [64_001, 1, -65_000]));
    let at = raw.windows(12).position(|w| w == echo(B)).unwrap();
    raw[at..at + 12].copy_from_slice(&echo(edge));
    assert!(decode_reply(&raw, &[edge]).is_err());
}
