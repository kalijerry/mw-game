//! 两端都能看到的试航海域与回击核对。
use super::{hull, Client, Stage, CORE};
use crate::vehicle_rig::chunks;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry};
use std::collections::BTreeMap;

pub(super) fn sea(blocks: &Registry) -> BTreeMap<ChunkPos, Chunk> {
    let mut all = BTreeMap::<ChunkPos, Chunk>::new();
    let water = blocks.lookup("base:water").unwrap();
    let stone = blocks.lookup("base:stone").unwrap();
    for c in chunks() {
        let chunk = all.entry(c).or_default();
        for x in 0..16 {
            for z in 0..16 {
                chunk.set(BlockPos::new(x, 0, z).local(), stone);
                for y in 1..8 {
                    chunk.set(BlockPos::new(x, y, z).local(), water);
                }
            }
        }
    }
    let mut put = |p: BlockPos, id| all.get_mut(&p.chunk()).unwrap().set(p.local(), id);
    for x in 1..=3 {
        for z in -2..=3 {
            put(BlockPos::new(x, 7, z), stone);
        }
    }
    let planks = blocks.lookup("base:planks").unwrap();
    for x in -2..=2 {
        for z in -6..=5 {
            put(CORE.offset([x, -1, z]), planks);
            if z == -5 || z == 5 {
                put(CORE.offset([x, 0, z]), planks);
            }
        }
    }
    for (at, part) in [
        ([0, 0, 0], "base:vehicle_core:south"),
        ([0, 0, 3], "base:vehicle_engine"),
        ([0, -2, 4], "base:vehicle_propeller"),
        ([0, -1, -2], "base:gun_loader"),
        ([0, 0, -2], "base:gun_ring_light"),
        ([0, 1, -2], "base:planks"),
        ([0, 1, -3], "base:gun_barrel"),
        ([0, 1, -4], "base:gun_barrel"),
    ] {
        put(CORE.offset(at), blocks.lookup(part).unwrap());
    }
    all
}

/// 在玩家首次开火前，场上唯一能开炮的另一方就是敌舰。
pub(super) fn return_fire(s: &mut Stage, own: u32) {
    let before = hull(&s.all[0], own);
    assert_eq!(before, hull(&s.all[1], own));
    let idle = FrameInput::default();
    let hit = |all: &[Client; 2]| {
        all[0]
            .guns
            .events
            .iter()
            .find(|e| e.kind == 2 && e.space == own && all[1].guns.events.contains(e))
            .copied()
    };
    for _ in 0..22 {
        if hit(&s.all).is_some() {
            break;
        }
        s.wait(idle, 0.65);
    }
    let strike = hit(&s.all).expect("两端都应看到敌舰炮弹命中本舰");
    s.run("两端看到本舰同样的破口", idle, |all| {
        let now = hull(&all[0], own);
        !now.is_empty() && now.len() < before.len() && now == hull(&all[1], own)
    });
    let after = hull(&s.all[0], own);
    assert!(after.iter().all(|(at, b)| before.get(at) == Some(b)));
    println!(
        "敌舰炮弹命中 {strike:?}，玩家船由 {} 格减到 {} 格",
        before.len(),
        after.len()
    );
}
