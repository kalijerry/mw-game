//! 掉落物存档字节与域取走后的互认：存档字节不因接线而变。

use mw_mod_drops::DropsSystem;
use std::sync::Arc;

struct Empty;
impl mw_world::ChunkSource for Empty {
    fn generate(&self, _: mw_world::ChunkPos) -> mw_world::Chunk {
        mw_world::Chunk::default()
    }
}

/// 只借它登记好的方块表与物品表，不推进模拟。
pub(super) fn catalog_game() -> crate::VoxelGame {
    let cfg = mw_stream::StreamConfig {
        threads: 1,
        radius_h: 1,
        radius_v: 1,
        ..Default::default()
    };
    crate::VoxelGame::open_remote(
        &Default::default(),
        Arc::new(Empty),
        glam::Vec3::ZERO,
        cfg,
        Default::default(),
    )
    .unwrap()
}

fn items() -> Arc<mw_items::ItemRegistry> {
    Arc::new(crate::default_items().unwrap().0)
}

#[test]
fn drops_bytes_stay_in_the_plain_format_and_survive_a_domain_take() {
    use mw_mod_drops::{DropsDomain, DropsRead, DropsStage, Intent};
    use mw_runtime::action::Domain;
    let items = items();
    let mut drops = DropsSystem::default().with_items(items.clone());
    let dirt = items.id("dirt").unwrap();
    drops.scatter([1.5, 70.0, 2.5], dirt.0, 9, 64, 0.0);
    drops.spawn([3.5, 70.0, 2.5], [0.0; 3], dirt.0, 2, 0.0);
    let before = drops.legacy_bytes();
    assert_eq!(before[0], 4, "接入物品表不改单机的版本，位置是双精度");
    let id = drops.near([1.5, 70.0, 2.5], 0.5)[0].id;
    let intent = Intent::Take {
        id,
        max: u32::MAX,
        expect: None,
    };
    let checked = DropsDomain::check(&drops, &intent).unwrap();
    let mut stage = DropsStage::default();
    DropsDomain::apply(&drops, &mut stage, &checked.plan).unwrap();
    mw_mod_drops::commit(&mut drops, stage, 0);
    let after = drops.legacy_bytes();
    let mut reread = DropsSystem::default().with_items(items);
    reread.load_legacy(&after).unwrap();
    assert_eq!(reread.legacy_bytes(), after);
    assert_ne!(after, before);
}

#[test]
#[ignore = "单机容器快照对照计时，不在普通测试中断言速度"]
fn container_snapshot_cost() {
    use super::{Aim, SpecTable, TerrainSnap};
    use mw_mod_terrain::{TerrainRead, TerrainState};
    use mw_world::{BlockRegistry, Chunk, ChunkPos, World};
    use std::{hint::black_box, time::Instant};
    let game = catalog_game();
    let reg = game.registry();
    let specs = Arc::new(SpecTable::build(reg, game.items(), game.bindings()));
    let mut world = World::new();
    let pos = [8, 8, 8];
    let block = reg.lookup("base:chest").unwrap();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(block));
    let state = TerrainState::default();
    let full = || TerrainSnap::capture(&world, reg, specs.clone(), &state, pos, Aim::Block(pos));
    let one = || TerrainSnap::container(&world, specs.clone(), pos);
    let a = full();
    let b = one();
    assert_eq!(b.block(pos), Some(block));
    assert_eq!(a.block(pos), b.block(pos));
    for x in 1..=15 {
        assert_eq!(a.solid([x, 8, 8]), b.solid([x, 8, 8]));
    }
    for (name, f, n) in [
        ("full", &full as &dyn Fn() -> TerrainSnap, 100),
        ("one", &one, 100_000),
    ] {
        let start = Instant::now();
        for _ in 0..n {
            black_box(f());
        }
        eprintln!("{name} {} ns/op", start.elapsed().as_nanos() / n);
    }
}
