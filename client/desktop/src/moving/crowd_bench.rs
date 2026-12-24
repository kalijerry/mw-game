//! 大量生物同屏时画面这边每帧和每次收包的 CPU 耗时，不含显卡绘制。默认不跑：
//! `CROWD=64,1000 cargo test --release -p mw-desktop --lib crowd_bench -- --ignored --nocapture`。
use super::Moving;
use glam::{DVec3, Vec3};
use mw_graphics::voxel::pack::Tier;
use mw_graphics::Renderer;
use mw_play::{RemoteActor, VoxelGame};
use mw_scene::scene::Frame;
use mw_world::environment::Environment;
use mw_world::Coord;
use std::time::Instant;

/// 生物铺满的正方形边长，毫米。
const FIELD: Coord = 576_000;
const ROUNDS: u32 = 12;

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1e3
}

/// 收一次包，每只比上次走了 0.35 格。给出安装这一份花的毫秒，不含造数据。
fn send(game: &mut VoxelGame, n: usize, serial: u32, kinds: &[String]) -> f64 {
    let side = (n as f64).sqrt().ceil() as Coord;
    let actors = (0..n as Coord).map(|i| RemoteActor {
        id: i as u64,
        kind: kinds[i as usize % kinds.len()].clone(),
        pos_mm: [
            (i % side) * FIELD / side - FIELD / 2 + Coord::from(serial) * 350,
            64_000,
            (i / side) * FIELD / side - FIELD / 2,
        ],
        vel_mm_s: [0; 3],
        yaw_mdeg: 90_000,
        hurt_seq: 0,
        down: false,
    });
    let env = Environment::new(24_000).unwrap();
    let actors: Vec<_> = actors.collect();
    let t = Instant::now();
    game.apply_remote_wildlife(serial.into(), 1, env, actors);
    ms(t)
}

fn case(n: usize, middle: bool) {
    let (models, _) = crate::voxel_pack::models();
    let mut gpu = Renderer::offscreen([320, 200], false).unwrap();
    let mut game = crate::test_game::blank(&models);
    let names = game.actor_kind_table().names().iter();
    let wild = names.filter(|k| k.starts_with("base:fauna_") || k.starts_with("base:animal_"));
    let kinds: Vec<String> = wild.cloned().collect();
    crate::voxel_view::enable(&mut gpu, &game.tile_blocks(), &game.tile_names(), Tier::Low)
        .unwrap();
    let mut moving = Moving::default();
    let edge = if middle { 0. } else { FIELD as f64 / 2e3 };
    let frame = Frame {
        eye: DVec3::new(0., 66., edge),
        forward: Vec3::NEG_Z,
        up: Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 70.,
        far: 220.,
    };
    let mut sum = [0.; 4];
    send(&mut game, n, 1, &kinds);
    for i in 0..=ROUNDS {
        let receive = send(&mut game, n, i + 2, &kinds);
        let t = Instant::now();
        let actors = game.actor_instances(0.5);
        let instances = ms(t);
        assert_eq!(actors.len(), n);
        let t = Instant::now();
        moving.draw(&mut gpu, &mut game, &actors, &frame);
        let draw = ms(t);
        let t = Instant::now();
        std::hint::black_box(game.hit_actor([0., 66., 0.], [0., -0.1, 1.], 5.));
        let aim = ms(t);
        // 第一帧要上传造型，不算进平均。
        if i > 0 {
            for (to, v) in sum.iter_mut().zip([receive, instances, draw, aim]) {
                *to += v / f64::from(ROUNDS);
            }
        }
    }
    let batched = gpu.voxels().unwrap().0.creature_count();
    let [receive, instances, draw, aim] = sum;
    println!(
        "n={n} middle={middle} batched={batched} | frame={:.2} instances={instances:.2} draw={draw:.2} | receive={receive:.2} one hit_actor={aim:.2}",
        instances + draw,
    );
}

#[test]
#[ignore = "基准，要几十秒"]
fn crowd_bench() {
    let pick = std::env::var("CROWD").unwrap_or_else(|_| "64,1000,5000".into());
    for n in pick.split(',').map(|v| v.parse().unwrap()) {
        case(n, true);
        case(n, false);
    }
}
