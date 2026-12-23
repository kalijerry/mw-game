//! 画面上的敌怪走得匀：服务端每 250 毫秒报一次位置，任何帧率下每帧挪的距离都一样大。
//! 只查画面数据，用一个联机端照服务端的说法摆生物，不开服务。
#![cfg(feature = "combat")]

mod kit;

use kit::blank_remote;
use mw_play::{RemoteActor, VoxelGame, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_world::{environment::Environment, BlockRegistry, Chunk, ChunkPos, Coord, LocalPos};

const SPAN_MS: u64 = 3_000;
/// 两次报位置之间的毫秒数。
const REPORT_MS: u64 = 250;
/// 每秒 2.2 米，一次报告之间走这么多毫米。
const STRIDE_MM: Coord = 550;

/// 装好脚下的石面，远端帧才会推进。
fn ready() -> VoxelGame {
    let mut game = blank_remote(&Default::default());
    game.apply_remote_spawn([2.5, 16., 3.5]);
    let stone = game.registry().lookup("base:stone").unwrap();
    let mut floor = Chunk::default();
    for x in 0..16 {
        for z in 0..16 {
            floor.set(LocalPos::new(x, 15, z), stone);
        }
    }
    game.apply_remote_chunk(ChunkPos::new(0, 1, 0), Chunk::default());
    game.apply_remote_chunk(ChunkPos::new(0, 0, 0), floor);
    game
}

#[test]
fn mobs_glide_evenly_at_any_frame_rate() {
    // 帧率都能整除一次报告的间隔。
    for fps in [20, 60, 144] {
        let mut game = ready();
        let every = fps * REPORT_MS / 1_000;
        let (mut begin, mut before, mut widest) = (None, None::<glam::DVec3>, 0f64);
        let mut reports = 0;
        for n in 0..SPAN_MS * fps / 1_000 {
            if n % every == 0 {
                let mob = RemoteActor {
                    id: 7,
                    kind: MOB_WANDERER_KIND.to_owned(),
                    pos_mm: [2_500 + STRIDE_MM * reports as Coord, 16_000, 1_500],
                    vel_mm_s: [2_200, 0, 0],
                    yaw_mdeg: 0,
                    hurt_seq: 0,
                    down: false,
                };
                reports += 1;
                let env = Environment::new(24_000).unwrap();
                game.apply_remote_wildlife(reports, reports, env, [mob]);
            }
            let out = game.frame(&FrameInput::default(), 1. / fps as f32);
            let me = out.actors.iter().find(|a| a.id == 7).expect("敌怪还在");
            let now = glam::DVec3::from(me.pos);
            begin.get_or_insert(now);
            widest = widest.max((now - before.unwrap_or(now)).with_y(0.).length());
            before = Some(now);
        }
        let walked = (before.unwrap() - begin.unwrap()).with_y(0.).length();
        assert!(walked > 4., "敌怪没有走过来：{walked} 米");
        // 位置每次跳 55 厘米，画面不能跟着跳。
        let even = 2.2 / fps as f64;
        assert!(
            widest < even * 1.6,
            "{fps} 帧时画面一帧挪了 {widest} 米，匀速只该 {even} 米"
        );
    }
}
