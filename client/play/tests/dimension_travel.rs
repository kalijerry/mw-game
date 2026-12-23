//! #937 第 5 步（续）：`/dim` 的创建与换维、落点、网格撤换、带维度的重生点与存读。
//! 按需建维度、落点搜索和带维度的重生点服务端还没有（#3351），这几条留在旧单机上。
mod kit;
use kit::{blank_remote, cfg_near as cfg};
use mw_play::{DamageSource, VoxelGame};
use mw_scene::voxel::models::Models;
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos};
use mw_worldgen::dimension::DimensionId;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

fn nether() -> DimensionId {
    DimensionId::parse("base:nether").unwrap()
}

fn root(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mw-dimtravel-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

/// 帧推进到没有在等落点、玩家脚下与所在区块载入。时间不走。
fn arrive(game: &mut VoxelGame) -> Vec<mw_play::FrameOutput> {
    let mut outs = Vec::new();
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline {
        outs.push(game.frame(&Default::default(), 0.0));
        let f = game.player().body.pos;
        let below = BlockPos::new(
            f.x.floor() as Coord,
            f.y.floor() as Coord - 1,
            f.z.floor() as Coord,
        );
        if !game.arriving() && game.block(below).is_some() && game.stream_is_idle() {
            return outs;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    panic!("没有落定：{:?}", game.player().body.pos);
}

fn feet(game: &VoxelGame) -> BlockPos {
    let f = game.player().body.pos;
    BlockPos::new(
        f.x.floor() as Coord,
        f.y.floor() as Coord,
        f.z.floor() as Coord,
    )
}

/// 脚下实心、身体两格是空气、不在液体里。
fn assert_safe_stand(game: &VoxelGame) {
    let p = feet(game);
    let reg = game.registry();
    let at = |dy: i32| {
        game.block(BlockPos::new(p.x, p.y + coord(dy), p.z))
            .expect("已载入")
    };
    assert!(
        reg.is_solid(at(-1)) && !reg.is_liquid(at(-1)),
        "脚下应是实心：{p:?}"
    );
    for dy in [0, 1] {
        assert!(
            !reg.is_solid(at(dy)) && !reg.is_liquid(at(dy)),
            "身体应是空气：{p:?}+{dy}"
        );
    }
}

fn newest_meta(dir: &Path) -> PathBuf {
    let mut metas: Vec<(u64, PathBuf)> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            let n = name
                .strip_prefix("world.")?
                .strip_suffix(".txt")?
                .parse()
                .ok()?;
            Some((n, dir.join(name)))
        })
        .collect();
    metas.sort();
    metas.pop().expect("有元数据").1
}

#[test]
fn dim_creates_switches_isolates_coordinates_and_lands_on_safe_ground() {
    let mut game = VoxelGame::new(937, cfg()).unwrap();
    arrive(&mut game);
    let home = game.player().body.pos;
    let at = BlockPos::new(feet(&game).x, feet(&game).y - 1, feet(&game).z);
    let glass = game.registry().lookup("base:glass").unwrap();
    game.set_block(at, glass);

    let a = game.dim_command("nether").unwrap();
    assert!(a.created && !a.stayed && !a.remembered);
    assert_eq!(a.dimension, nether());
    assert_eq!(game.active_dimension(), &nether());
    // 主维度、刚建的这个，加每局都登记的远外域和试验地块。
    assert_eq!(game.known_dimensions().len(), 4);
    arrive(&mut game);
    assert_safe_stand(&game);
    let there = game.player().body.pos;
    assert_ne!(game.block(at), Some(glass), "另一个维度看不到主维度的改动");

    // 已在该维度：不动。
    let again = game.dim_command("base:nether").unwrap();
    assert!(again.stayed && !again.created);
    assert_eq!(game.player().body.pos, there);

    // 回主维度落在离开处；再去下界落在上次离开处。
    let back = game.dim_command("overworld").unwrap();
    assert!(back.remembered && !back.created);
    arrive(&mut game);
    assert!((game.player().body.pos - home).length() < 0.01);
    assert_eq!(game.block(at), Some(glass));
    game.dim_command("nether").unwrap();
    arrive(&mut game);
    assert!((game.player().body.pos - there).length() < 0.01);

    assert!(game.dim_command("Bad Name").is_err());
    assert!(game.dim_command("a:b:c").is_err());
    assert_eq!(game.active_dimension(), &nether());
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

#[test]
fn death_respawns_into_the_bound_dimension_and_falls_back_to_the_main_spawn() {
    let mut game = VoxelGame::new(937, cfg()).unwrap();
    arrive(&mut game);
    assert_eq!(game.respawn_dimension(), &DimensionId::main());
    game.dim_command("nether").unwrap();
    arrive(&mut game);
    let bound = game.player().body.pos;
    game.set_respawn(Some(bound));
    assert_eq!(game.respawn_dimension(), &nether());

    game.dim_command("overworld").unwrap();
    arrive(&mut game);
    game.apply_damage(DamageSource::Command, u32::MAX);
    assert!(game.respawn());
    assert_eq!(game.active_dimension(), &nether(), "回到绑定的维度");
    arrive(&mut game);
    assert!((game.player().body.pos - bound).length() < 0.5);

    // 在下界死亡但没有个人重生点：回主维度的世界出生点。
    game.set_respawn(None);
    assert_eq!(game.respawn_dimension(), &DimensionId::main());
    game.apply_damage(DamageSource::Command, u32::MAX);
    assert!(game.respawn());
    assert_eq!(game.active_dimension(), &DimensionId::main());
    assert_eq!(game.player().body.pos, game.spawn());
}

#[test]
fn bed_binding_carries_the_dimension() {
    let mut game = VoxelGame::new(937, cfg()).unwrap();
    arrive(&mut game);
    game.dim_command("nether").unwrap();
    arrive(&mut game);
    let f = feet(&game);
    game.bind_bed_respawn(BlockPos::new(f.x, f.y - 1, f.z));
    assert_eq!(game.respawn_dimension(), &nether());
    assert!(game.respawn_bed().is_some());
    game.set_respawn(Some(glam::DVec3::new(1.5, 70.0, 1.5)));
    assert!(game.respawn_bed().is_none(), "换了点就解除床绑定");
}

#[test]
fn per_dimension_positions_and_respawn_dimension_survive_reload_and_old_saves_stay_main() {
    let dir = root("reload");
    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    arrive(&mut game);
    assert_eq!(game.respawn_dimension(), &DimensionId::main());
    game.dim_command("nether").unwrap();
    arrive(&mut game);
    let there = game.player().body.pos;
    game.set_respawn(Some(there));
    game.dim_command("overworld").unwrap();
    arrive(&mut game);
    let home = game.player().body.pos;
    game.save().unwrap();
    drop(game);

    let meta = std::fs::read_to_string(newest_meta(&dir)).unwrap();
    assert!(
        meta.contains("record respawn.dimension base:nether"),
        "{meta}"
    );
    assert!(meta.contains("record player.at.base-nether "), "{meta}");

    let mut game = VoxelGame::open(Some(dir.clone()), 937, cfg()).unwrap();
    assert_eq!(game.active_dimension(), &DimensionId::main());
    assert_eq!(game.respawn_dimension(), &nether());
    assert_eq!(game.respawn_override(), Some(there));
    assert_eq!(game.last_position(&nether()), Some(there));
    // 重生点在下界，在主维度死亡也回到下界。
    game.apply_damage(DamageSource::Command, u32::MAX);
    assert!(game.respawn());
    assert_eq!(game.active_dimension(), &nether());
    arrive(&mut game);
    game.dim_command("overworld").unwrap();
    arrive(&mut game);
    assert!((game.player().body.pos - home).length() < 0.5);
    drop(game);
    let _ = std::fs::remove_dir_all(dir);
}
