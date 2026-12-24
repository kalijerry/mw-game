//! 换维时旧维度的网格撤下、换回来重新出齐。落点、重生和重开存档见 net-glue 的
//! hosted/creatures/dimension_travel.rs。
mod kit;
use kit::blank_remote;
use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_world::{BlockRegistry, Chunk, ChunkPos, Coord, LocalPos};
use mw_worldgen::dimension::DimensionId;
use std::collections::HashSet;
use std::time::{Duration, Instant};

fn nether() -> DimensionId {
    DimensionId::parse("base:nether").unwrap()
}

/// 装入原点周围的区块，中间一层铺石板。
fn feed(game: &mut VoxelGame, revision: u64) {
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 0, z), stone);
        }
    }
    for cx in -1..=1 {
        for cy in -1..=1 {
            for cz in -1..=1 {
                let chunk = if cy == 0 {
                    floor.clone()
                } else {
                    Chunk::default()
                };
                game.apply_remote_scene(ChunkPos::new(cx, cy, cz), revision, chunk, []);
            }
        }
    }
}

/// 把这一帧的网格增删记到渲染器现有集合上。
fn track(live: &mut HashSet<[Coord; 3]>, o: &mw_play::FrameOutput) {
    for k in &o.removed {
        live.remove(k);
    }
    live.extend(
        o.meshes
            .iter()
            .map(|m| m.key.map(|v| Coord::try_from(v).unwrap())),
    );
}

/// 帧推进到连续两百帧没有网格增删。
fn mesh_all(game: &mut VoxelGame, live: &mut HashSet<[Coord; 3]>) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut quiet = 0;
    while quiet < 200 || live.is_empty() {
        assert!(Instant::now() < deadline, "网格没有出齐");
        let o = game.frame(&Default::default(), 0.0);
        quiet = if o.meshes.is_empty() && o.removed.is_empty() {
            quiet + 1
        } else {
            0
        };
        track(live, &o);
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn switching_withdraws_old_meshes_and_remeshes_the_returning_dimension() {
    let mut game = blank_remote(&Models::default());
    game.apply_remote_spawn([2.5, 2., 3.5]);
    let mut live: HashSet<[Coord; 3]> = HashSet::new();
    feed(&mut game, 1);
    mesh_all(&mut game, &mut live);
    let main_live = live.clone();

    for (dim, revision) in [(nether(), 2), (DimensionId::main(), 3)] {
        let old = live.clone();
        game.enter_remote_dimension(&dim);
        let out = game.frame(&Default::default(), 0.0);
        assert!(out
            .removed
            .iter()
            .copied()
            .collect::<HashSet<_>>()
            .is_superset(&old));
        track(&mut live, &out);
        assert!(live.is_empty(), "旧维度的网格全部撤下：{live:?}");
        game.apply_remote_spawn([2.5, 2., 3.5]);
        feed(&mut game, revision);
        mesh_all(&mut game, &mut live);
    }
    assert_eq!(live, main_live, "换回来重新出齐主维度的网格");
}
