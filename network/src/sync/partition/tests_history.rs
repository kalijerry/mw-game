//! 服务端分区历史测试：序号、代次、淘汰与读取。

use super::tests::{moved, spawn};
use super::*;
use mw_world::ChunkPos;

const A: ChunkPos = ChunkPos { x: 0, y: 0, z: 0 };
const B: ChunkPos = ChunkPos { x: 1, y: 0, z: 0 };

fn cfg(frames: usize, bytes: usize) -> HistoryConfig {
    HistoryConfig {
        frames_per_chunk: frames,
        total_bytes: bytes,
    }
}
fn mv(chunk: ChunkPos, res: u64, id: u64, x: i32) -> Op {
    Op::Move {
        chunk,
        res,
        delta: moved(id, x),
    }
}

#[test]
fn one_publish_shares_one_sequence_and_spawn_residency_equals_it() {
    let mut h = History::new(cfg(256, usize::MAX));
    assert_eq!(h.publish(&[]), None);
    assert_eq!(h.next_seq(), 1, "空批不消耗序号");
    let s = h
        .publish(&[
            Op::Spawn {
                chunk: A,
                delta: spawn(1, 0),
            },
            Op::Spawn {
                chunk: B,
                delta: spawn(2, 0),
            },
        ])
        .unwrap();
    assert_eq!(s, 1);
    let (ea, _) = h.head(A).unwrap();
    let Read::Frames(fs) = h.read(A, ea, 0) else {
        panic!()
    };
    assert_eq!((fs[0].events[0].seq, fs[0].events[0].res), (1, 1));
    assert_eq!(h.publish(&[mv(A, 1, 1, 5)]), Some(2));
    assert_eq!(h.head(A).unwrap().1, 2, "A 修订号加一");
    assert_eq!(h.head(B).unwrap().1, 1, "B 未变");
}

#[test]
fn read_states_current_frames_and_snapshot() {
    let mut h = History::new(cfg(4, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(1, 0),
    }]);
    let (epoch, r) = h.head(A).unwrap();
    assert_eq!(h.read(A, epoch, r), Read::Current);
    for x in 0..6 {
        h.publish(&[mv(A, 1, 1, x)]);
    }
    // 只保留最近 4 帧（修订 4..=7）。
    assert!(matches!(h.read(A, epoch, 3), Read::Frames(f) if f.len() == 4));
    assert_eq!(
        h.read(A, epoch, 2),
        Read::NeedSnapshot,
        "落后到保留范围之前"
    );
    assert_eq!(h.read(A, epoch + 1, 7), Read::NeedSnapshot, "代次不符");
    assert_eq!(h.read(A, epoch, 99), Read::NeedSnapshot, "修订号超前");
    assert_eq!(h.read(B, 1, 0), Read::NeedSnapshot, "区块无历史");
    assert_eq!(h.stats().trimmed_frames, 3);
}

#[test]
fn unload_and_recreate_gets_new_epoch() {
    let mut h = History::new(cfg(256, usize::MAX));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(1, 0),
    }]);
    let (old, rev) = h.head(A).unwrap();
    h.unload(A);
    assert_eq!(h.stats().bytes, 0);
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(2, 0),
    }]);
    let (new, new_rev) = h.head(A).unwrap();
    assert_ne!(old, new);
    assert_eq!(new_rev, 1, "修订号重置，但代次不同所以不会混淆");
    assert_eq!(h.read(A, old, rev), Read::NeedSnapshot);
}

#[test]
fn byte_budget_evicts_from_largest_chunk_and_keeps_latest_frame() {
    // 每帧 48 + 96 = 144 字节；上限 600 字节约 4 帧。
    let mut h = History::new(cfg(256, 600));
    h.publish(&[Op::Spawn {
        chunk: B,
        delta: spawn(2, 0),
    }]);
    for x in 0..10 {
        h.publish(&[mv(A, 1, 1, x)]);
        assert!(h.stats().bytes <= 600);
    }
    // B 只有一帧，A 吃掉了淘汰。
    let (eb, rb) = h.head(B).unwrap();
    assert_eq!(h.read(B, eb, 0), h.read(B, eb, rb - 1));
    let (ea, ra) = h.head(A).unwrap();
    assert_eq!(h.read(A, ea, 0), Read::NeedSnapshot, "被挤掉的客户端要快照");
    assert!(matches!(h.read(A, ea, ra - 1), Read::Frames(f) if f.len() == 1));
    assert!(h.stats().evicted_frames > 0);
}

#[test]
fn single_oversize_stream_is_not_emptied() {
    let mut h = History::new(cfg(256, 10));
    h.publish(&[Op::Spawn {
        chunk: A,
        delta: spawn(1, 0),
    }]);
    let (e, r) = h.head(A).unwrap();
    assert!(h.stats().bytes > 10, "最新帧始终保留，预算由上层限制区块数");
    assert_eq!(h.read(A, e, r), Read::Current);
}
