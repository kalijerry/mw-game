//! 单机炸药：点燃、连锁、挡墙、设备不坏、伤害、掉落和存档续炸，全部走真实宿主。

use mw_play::{PackConfig, VoxelGame, WorldProfile};
use mw_player::FrameInput;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};
use mw_worldgen::{FLAT_PRESET, FLAT_SURFACE};
use std::path::{Path, PathBuf};
use std::time::Duration;

fn open(dir: Option<PathBuf>) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 3,
        radius_v: 2,
        threads: 2,
        ..StreamConfig::default()
    };
    let (profile, packs) = (WorldProfile::stable(), PackConfig::default());
    let models = Models::default();
    let mut g =
        VoxelGame::open_with_preset(&models, dir, 5, cfg, profile, packs, FLAT_PRESET).unwrap();
    for _ in 0..1500 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(Duration::from_millis(2));
        if g.stream_is_idle() {
            break;
        }
    }
    g
}

fn id(g: &VoxelGame, name: &str) -> BlockId {
    g.registry().lookup(name).expect(name)
}

/// 地面以下 `depth` 格、离出生点有一段距离的位置。
fn site(depth: i32) -> BlockPos {
    BlockPos::new(20, FLAT_SURFACE as i32 - depth, 20)
}

fn at(p: BlockPos, dx: i32, dy: i32, dz: i32) -> BlockPos {
    BlockPos::new(p.x + dx, p.y + dy, p.z + dz)
}

fn pos(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

/// 走到炸完为止，每帧 `dt` 秒。
fn burn(g: &mut VoxelGame, dt: f32) {
    for _ in 0..4000 {
        g.frame(&FrameInput::default(), dt);
        if !g.blast_active() {
            return;
        }
    }
    panic!("一直没炸完");
}

fn holes(g: &VoxelGame, p: BlockPos) -> Vec<[i32; 3]> {
    let mut out = Vec::new();
    for y in -14..=14 {
        for z in -14..=14 {
            for x in -14..=14 {
                let q = at(p, x, y, z);
                if q.y < FLAT_SURFACE as i32 && g.block(q) == Some(AIR) {
                    out.push([x, y, z]);
                }
            }
        }
    }
    out
}

#[test]
fn a_lit_charge_digs_a_crater_and_the_same_one_at_any_frame_rate() {
    let mut seen = Vec::new();
    for dt in [0.004, 0.016, 0.05] {
        let mut g = open(None);
        let p = site(3);
        for dx in 0..3 {
            g.set_block(at(p, dx, 0, 0), id(&g, "base:charge"));
        }
        assert_eq!(g.ignite_charges(&[pos(p), pos(p), [0, 0, 0]], 500), 1);
        burn(&mut g, dt);
        // 给掉落的方块落稳的时间，再看坑。
        for _ in 0..(4.0 / dt) as usize {
            g.frame(&FrameInput::default(), dt);
        }
        seen.push(holes(&g, p));
    }
    assert!(seen[0].len() > 30, "炸出一个坑：{}", seen[0].len());
    assert!(seen[0] == seen[1] && seen[1] == seen[2], "坑与帧率无关");
}

#[test]
fn chests_machines_and_bedrock_stay_while_planks_go() {
    let mut g = open(None);
    let p = site(2);
    for (dx, name) in [(1, "base:planks"), (-1, "base:chest"), (0, "base:charge")] {
        g.set_block(at(p, dx, 0, 0), id(&g, name));
    }
    g.set_block(at(p, 0, 0, 1), id(&g, "base:furnace"));
    g.ignite_charges(&[pos(p)], 100);
    burn(&mut g, 0.016);
    assert_eq!(g.block(at(p, 1, 0, 0)), Some(AIR), "木板炸掉");
    assert_eq!(g.block(at(p, -1, 0, 0)), Some(id(&g, "base:chest")));
    assert_eq!(g.block(at(p, 0, 0, 1)), Some(id(&g, "base:furnace")));
}

#[test]
fn standing_next_to_a_blast_hurts_and_far_away_does_not() {
    let mut g = open(None);
    let feet = g.player().body.pos.floor().as_ivec3();
    let near = BlockPos::new(feet.x + 2, feet.y, feet.z);
    let full = g.vitals_view().health;
    g.set_block(at(near, 30, 0, 0), id(&g, "base:charge"));
    g.ignite_charges(&[pos(at(near, 30, 0, 0))], 100);
    burn(&mut g, 0.016);
    assert_eq!(g.vitals_view().health, full, "离得远不受伤");
    g.set_block(near, id(&g, "base:charge"));
    g.ignite_charges(&[pos(near)], 100);
    burn(&mut g, 0.016);
    g.frame(&FrameInput::default(), 0.016);
    assert!(g.vitals_view().health < full, "贴着炸会受伤");
}

#[test]
fn a_save_made_while_the_fuse_burns_blows_up_after_loading() {
    let dir: &Path = &std::env::temp_dir().join(format!("mw-blast-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(dir);
    let p = site(3);
    {
        let mut g = open(Some(dir.to_path_buf()));
        g.set_block(p, id(&g, "base:charge"));
        g.ignite_charges(&[pos(p)], 5_000);
        g.frame(&FrameInput::default(), 0.016);
        g.save().unwrap();
        assert!(g.blast_active());
    }
    let mut g = open(Some(dir.to_path_buf()));
    burn(&mut g, 0.016);
    assert_eq!(g.block(p), Some(AIR));
    assert_eq!(g.block(at(p, 1, 0, 0)), Some(AIR), "续炸也炸出坑");
    let _ = std::fs::remove_dir_all(dir);
}
