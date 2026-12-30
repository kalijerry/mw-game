//! 核对权威拆建、区块进出、未知远程地形与场景隔离的远景画面。

use glam::{DVec3, Vec3};
use mw_play::{bench, PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, ChunkSource, LocalPos, AIR};
use mw_worldgen::dimension::DimensionId;
use std::num::NonZeroU64;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Deferred;

impl ChunkSource for Deferred {
    fn generate(&self, _: ChunkPos) -> Chunk {
        panic!("等待真实快照");
    }

    fn try_generate(&self, _: ChunkPos) -> Option<Chunk> {
        None
    }

    fn deferred(&self) -> bool {
        true
    }
}

fn open() -> (VoxelGame, Chunk) {
    let mut game = VoxelGame::open_remote(
        &Models::default(),
        Arc::new(Deferred),
        Vec3::ZERO,
        StreamConfig {
            threads: 1,
            radius_h: 1,
            radius_v: 1,
            ..Default::default()
        },
        PackConfig::default(),
    )
    .unwrap();
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 1, z), stone);
        }
    }
    game.apply_remote_spawn([7.5, 2., 7.5]);
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), floor.clone());
    (game, floor)
}

fn accept(game: &mut VoxelGame, at: BlockPos, serial: u64, snapshot: Chunk) {
    let key = NonZeroU64::new(serial).unwrap();
    let mut sent = false;
    game.send_remote_edits(|pos, _, _| {
        assert_eq!(pos, at);
        assert!(!sent);
        sent = true;
        Some(key)
    });
    assert!(sent);
    game.await_remote_snapshot(key);
    game.apply_remote_chunk(at.chunk(), snapshot);
}

const SIGHT: f32 = 512.;
const EYE: DVec3 = DVec3::new(300., 8., 8.);

#[test]
fn confirmed_builds_show_only_while_the_live_mesh_is_away() {
    let (mut game, mut snapshot) = open();
    let at = bench::probe::place_nearby_block(&mut game).unwrap();
    snapshot.set(at.local(), game.block(at).unwrap());
    accept(&mut game, at, 1, snapshot.clone());
    game.forget_remote_chunk(at.chunk());
    let out = game.space_draws(EYE, SIGHT);
    let [silhouette] = out.frames.as_slice() else {
        panic!("应显示一段已经确认的建筑轮廓");
    };
    assert!(!silhouette.hidden);
    assert_eq!(silhouette.place.at, DVec3::ZERO);
    assert_eq!(silhouette.meshes.len(), 1);
    assert!(!silhouette.meshes[0].opaque.is_empty());
    let id = silhouette.id;
    assert!(game.giant_reach(EYE) > 220.);

    game.apply_remote_chunk(at.chunk(), snapshot.clone());
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let terrain = game.frame(&FrameInput::default(), 0.);
        let out = game.space_draws(EYE, SIGHT);
        if terrain.meshes.iter().any(|mesh| mesh.key == [0; 3]) {
            assert!(out.gone.contains(&id));
            assert!(out.frames.is_empty());
            break;
        }
        assert!(Instant::now() < deadline, "近景区块没有上屏");
        std::thread::sleep(Duration::from_millis(2));
    }

    // 再收到一个权威拆除，即使区块随后卸载，也不能出现原来的轮廓。
    snapshot.set(at.local(), AIR);
    game.apply_remote_chunk(at.chunk(), snapshot);
    game.forget_remote_chunk(at.chunk());
    assert!(game.space_draws(EYE, SIGHT).frames.is_empty());
}

#[test]
fn unknown_remote_terrain_and_other_scenes_supply_no_builds() {
    let (mut game, mut snapshot) = open();
    let at = bench::probe::place_nearby_block(&mut game).unwrap();
    snapshot.set(at.local(), game.block(at).unwrap());
    accept(&mut game, at, 1, snapshot.clone());
    game.forget_remote_chunk(at.chunk());
    let out = game.space_draws(EYE, SIGHT);
    let id = out.frames[0].id;

    game.enter_remote_dimension(&DimensionId::parse("base:test_realm").unwrap());
    game.apply_remote_chunk(at.chunk(), snapshot);
    game.forget_remote_chunk(at.chunk());
    let out = game.space_draws(EYE, SIGHT);
    assert!(out.gone.contains(&id));
    assert!(out.frames.is_empty());
    let (mut other_world, floor) = open();
    other_world.apply_remote_chunk(at.chunk(), floor);
    other_world.forget_remote_chunk(at.chunk());
    assert!(other_world.space_draws(EYE, SIGHT).frames.is_empty());
}

#[test]
fn rejected_or_unconfirmed_predictions_leave_no_mesh() {
    for reject in [true, false] {
        let (mut game, _) = open();
        let at = bench::probe::place_nearby_block(&mut game).unwrap();
        let key = NonZeroU64::new(1).unwrap();
        game.send_remote_edits(|_, _, _| Some(key));
        if reject {
            game.reject_remote_edit(key);
            assert_eq!(game.block(at), Some(AIR));
        } else {
            game.await_remote_snapshot(key);
        }
        game.revoke_remote_scene(at.chunk());
        assert!(game.space_draws(EYE, SIGHT).frames.is_empty());
    }
}

#[test]
fn teleport_keeps_confirmed_build_but_disconnect_retires_it() {
    let (mut game, mut snapshot) = open();
    let at = bench::probe::place_nearby_block(&mut game).unwrap();
    snapshot.set(at.local(), game.block(at).unwrap());
    accept(&mut game, at, 1, snapshot);
    game.apply_remote_spawn(EYE.to_array());
    let out = game.space_draws(EYE, SIGHT);
    let id = out.frames[0].id;
    assert!(!out.frames[0].meshes.is_empty());
    let steady = game.space_draws(EYE, SIGHT);
    assert!(steady.gone.is_empty());
    assert!(steady.frames.iter().all(|f| f.meshes.is_empty()));
    game.suspend_remote();
    let out = game.space_draws(EYE, SIGHT);
    assert!(out.gone.contains(&id));
    assert!(out.frames.is_empty());
}

#[test]
fn previous_connection_cannot_seed_builds_from_a_late_snapshot() {
    let (mut game, mut snapshot) = open();
    let at = bench::probe::place_nearby_block(&mut game).unwrap();
    snapshot.set(at.local(), game.block(at).unwrap());
    let key = NonZeroU64::new(1).unwrap();
    game.send_remote_edits(|_, _, _| Some(key));
    game.await_remote_snapshot(key);
    game.suspend_remote();
    game.apply_remote_spawn([7.5, 2., 7.5]);
    game.apply_remote_chunk(at.chunk(), snapshot);
    game.revoke_remote_scene(at.chunk());
    assert!(game.space_draws(EYE, SIGHT).frames.is_empty());
}

// 每处离上一处 640 格，镜头在原地时只有第一处在雾内。
#[test]
fn visiting_257_build_sites_retires_the_oldest_mesh() {
    let (mut game, floor) = open();
    let mut first = None;
    for site in 0..=256 {
        let pos = ChunkPos::new(-40 * site, 0, 0);
        let x = pos.origin().x as f64;
        game.apply_remote_spawn([x + 7.5, 2., 7.5]);
        game.apply_remote_chunk(pos, floor.clone());
        let at = bench::probe::place_nearby_block(&mut game).unwrap();
        assert_eq!(at.chunk(), pos);
        let mut snapshot = floor.clone();
        snapshot.set(at.local(), game.block(at).unwrap());
        accept(&mut game, at, site as u64 + 1, snapshot);
        game.revoke_remote_scene(pos);
        if site == 0 {
            first = Some(game.space_draws(EYE, SIGHT).frames[0].id);
        }
    }
    let retired = game.space_draws(EYE, SIGHT);
    assert!(retired.gone.contains(&first.unwrap()));
    assert!(retired.frames.is_empty());
    let last = DVec3::new(-640. * 256., 0., 0.);
    let newest = game.space_draws(last + EYE, SIGHT);
    assert_eq!(newest.frames[0].place.at, last);
}
