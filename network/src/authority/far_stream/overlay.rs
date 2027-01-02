//! 冷启动、重挂区块及拆除屋顶时，从已经发布的权威场景补出下一层可见面。
//! 模拟线程只收集不可变引用，读列在后台执行，不触发区块加载、生成或磁盘读。
use super::{Column, Key, COUNT};
use crate::authority::state::Pubs;
use crate::sync::Scene;
use mw_world::{BlockId, BlockPos, ChunkPos, Coord, LocalPos, AIR, CHUNK_SIZE};
use std::collections::BTreeSet;
use std::sync::Arc;

pub(super) const WARM: usize = 512;

pub(super) fn capture(
    pubs: Pubs,
    key: Key,
    reset: bool,
    inspect: BTreeSet<ChunkPos>,
) -> Vec<Arc<Scene>> {
    if !reset && inspect.is_empty() {
        return Vec::new();
    }
    let Ok(guard) = pubs.read() else {
        return Vec::new();
    };
    if !reset {
        return inspect
            .into_iter()
            .filter_map(|pos| Some(guard.get(&pos)?.scene().clone()))
            .collect();
    }
    let [x, z] = key.origin().unwrap();
    let from = ChunkPos::new(
        x.div_euclid(Coord::from(CHUNK_SIZE)),
        Coord::MIN,
        Coord::MIN,
    );
    let end = (x + key.span()).div_euclid(Coord::from(CHUNK_SIZE));
    let range = z..z + key.span();
    guard
        .range(from..)
        .take_while(|(p, _)| p.x < end)
        .filter(|(p, _)| range.contains(&p.origin().z))
        .filter_map(|(_, published)| {
            let scene = published.scene();
            (!scene.chunk.is_empty()).then(|| scene.clone())
        })
        .take(WARM)
        .collect()
}

pub(super) fn tops(
    scenes: &[Arc<Scene>],
    key: Key,
    natural: &[Column],
) -> Vec<(BlockPos, BlockId)> {
    if scenes.is_empty() {
        return Vec::new();
    }
    let mut top = vec![None; COUNT];
    let mut heights: Vec<_> = natural.iter().map(|c| c.y).collect();
    let side = CHUNK_SIZE as u8;
    for scene in scenes {
        let origin = scene.pos.origin();
        let chunk = &scene.chunk;
        for dz in 0..side {
            for dx in 0..side {
                let x = origin.x + Coord::from(dx);
                let z = origin.z + Coord::from(dz);
                let Some(i) = key.slot(x, z) else { continue };
                for dy in (0..side).rev() {
                    let y = origin.y + Coord::from(dy);
                    if y <= heights[i] {
                        break;
                    }
                    let id = chunk.get(LocalPos::new(dx, dy, dz));
                    if id != AIR {
                        heights[i] = y;
                        top[i] = Some((BlockPos::new(x, y, z), id));
                        break;
                    }
                }
            }
        }
    }
    top.into_iter().flatten().collect()
}
