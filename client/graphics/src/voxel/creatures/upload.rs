//! 合批生物实例缓冲的打包与上一帧姿势匹配，从 `creatures.rs` 拆分以控制文件规模。

use mw_scene::voxel::creature::herd::{CreatureInstance, CREATURE_BYTES};
use std::collections::HashMap;
use std::hash::{BuildHasher, Hasher};

const SHARE: usize = 1000;
const MAX_SHARES: usize = 4;

pub(super) struct IdHasher(u64);

impl Hasher for IdHasher {
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }

    #[inline]
    fn write(&mut self, _: &[u8]) {
        unreachable!("u64 only")
    }

    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.0 = i.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

#[derive(Default)]
pub(super) struct BuildIdHasher;

impl BuildHasher for BuildIdHasher {
    type Hasher = IdHasher;

    fn build_hasher(&self) -> IdHasher {
        IdHasher(0)
    }
}

pub(super) type IdMap = HashMap<u64, usize, BuildIdHasher>;

/// 判断两帧生物数量与编号顺序是否完全相同。
pub(super) fn same_order(now: &[CreatureInstance], was: &[CreatureInstance]) -> bool {
    !now.is_empty() && now.len() == was.len() && now.iter().zip(was).all(|(a, b)| a.id == b.id)
}

/// 只打包本帧实例字节；数量大时并行分片。
pub(super) fn write_now(now: &[CreatureInstance], origin: [i64; 2], now_bytes: &mut Vec<u8>) {
    now_bytes.resize(now.len() * CREATURE_BYTES, 0);
    if now.len() < SHARE {
        for (one, dst) in now.iter().zip(now_bytes.chunks_exact_mut(CREATURE_BYTES)) {
            dst.copy_from_slice(&one.to_bytes(origin));
        }
        return;
    }
    let shares = now.len().div_ceil(SHARE).clamp(1, MAX_SHARES);
    let each = now.len().div_ceil(shares).max(1);
    let mut work = now
        .chunks(each)
        .zip(now_bytes.chunks_mut(each * CREATURE_BYTES));
    let first = work.next();
    let pack = |(src, dst): (&[CreatureInstance], &mut [u8])| {
        for (one, slot) in src.iter().zip(dst.chunks_exact_mut(CREATURE_BYTES)) {
            slot.copy_from_slice(&one.to_bytes(origin));
        }
    };
    std::thread::scope(|scope| {
        work.for_each(|pair| {
            scope.spawn(move || pack(pair));
        });
        if let Some(first) = first {
            pack(first);
        }
    });
}

/// 按 `now` 顺序打包上一帧姿势；刚出现的当作没动。
/// 复用了 `places` 哈希表，只在两帧先后不一致时填充；数量大时并行分片。
pub(super) fn write_was(
    now: &[CreatureInstance],
    was: &[CreatureInstance],
    origin: [i64; 2],
    places: &mut IdMap,
    was_bytes: &mut Vec<u8>,
) {
    was_bytes.resize(now.len() * CREATURE_BYTES, 0);
    let needs_map = now
        .iter()
        .enumerate()
        .any(|(i, one)| was.get(i).is_none_or(|w| w.id != one.id));
    if needs_map {
        places.clear();
        places.reserve(was.len());
        for (idx, w) in was.iter().enumerate() {
            places.insert(w.id, idx);
        }
    }
    let places_ref = if needs_map { Some(&*places) } else { None };
    let pack = |(base, (src, dst)): (usize, (&[CreatureInstance], &mut [u8]))| {
        for (k, (one, slot)) in src
            .iter()
            .zip(dst.chunks_exact_mut(CREATURE_BYTES))
            .enumerate()
        {
            let prev = if let Some(same) = was.get(base + k).filter(|w| w.id == one.id) {
                same
            } else if let Some(map) = places_ref {
                map.get(&one.id).map_or(one, |&idx| &was[idx])
            } else {
                one
            };
            slot.copy_from_slice(&prev.to_bytes(origin));
        }
    };
    if now.len() < SHARE {
        pack((0, (now, was_bytes.as_mut_slice())));
        return;
    }
    let shares = now.len().div_ceil(SHARE).clamp(1, MAX_SHARES);
    let each = now.len().div_ceil(shares).max(1);
    let mut work = now
        .chunks(each)
        .zip(was_bytes.chunks_mut(each * CREATURE_BYTES))
        .enumerate()
        .map(|(k, pair)| (k * each, pair));
    let first = work.next();
    std::thread::scope(|scope| {
        work.for_each(|share| {
            scope.spawn(move || pack(share));
        });
        if let Some(first) = first {
            pack(first);
        }
    });
}
