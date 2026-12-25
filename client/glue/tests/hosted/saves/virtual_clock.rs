//! 无头会话可选确定性虚拟时钟：默认关闭、合法 50ms 步加速 >20× 且无回拉、非法超速仍被拒绝。
use crate::{world, World};
use mw_play::Survival;
use mw_player::{FrameInput, MoveInput};
use std::time::Instant;

const DT: f32 = 0.05;
const FRAMES: usize = 200;
const HALF_LEG: usize = 6;

fn step_virtual(b: &mut mw_net_glue::Stepper, input: &FrameInput) {
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let mut survival = Survival {
        inv: &mut b.inv,
        items: &b.items,
        mode: b.mode,
    };
    b.game.frame_with(input, DT, &mut survival);
    b.net.send(&mut b.game, DT);
    b.net.tick().unwrap();
}

#[test]
fn virtual_clock_is_default_off_and_accelerates_legal_walking_over_20x() {
    let World {
        bench: mut b,
        _tmp,
        dir: _,
    } = world(2491);
    assert!(!b.net.virtual_clock_enabled());
    assert_eq!(b.net.virtual_clock_ms(), None);

    b.net.enable_virtual_clock();
    assert!(b.net.virtual_clock_enabled());
    assert_eq!(b.net.virtual_clock_ms(), Some(0));

    // 先跑 1 帧让本地会话在虚拟时钟域下建立首条路径记录。
    step_virtual(&mut b, &FrameInput::default());
    let start_ms = b.net.virtual_clock_ms().unwrap();
    let start_wall = Instant::now();
    let mut prev = b.game.player().body.pos;
    let mut moved_total = 0.0_f64;
    let mut max_step = 0.0_f64;
    let mut pulled = false;

    let mut t_recv = 0.0_f64;
    let mut t_frame = 0.0_f64;
    let mut t_send = 0.0_f64;
    let mut t_tick = 0.0_f64;

    for i in 0..FRAMES {
        let forward = if (i / HALF_LEG) % 2 == 0 { 1.0 } else { -1.0 };
        let input = FrameInput {
            movement: MoveInput {
                forward,
                ..Default::default()
            },
            ..Default::default()
        };
        let before = prev;
        let t0 = Instant::now();
        b.net.receive(&mut b.game, &b.items, &mut b.inv);
        let t1 = Instant::now();
        let after_recv = b.game.player().body.pos;
        if after_recv.distance(before) > 0.05 {
            pulled = true;
        }
        let mut survival = Survival {
            inv: &mut b.inv,
            items: &b.items,
            mode: b.mode,
        };
        b.game.frame_with(&input, DT, &mut survival);
        let t2 = Instant::now();
        b.net.send(&mut b.game, DT);
        let t3 = Instant::now();
        b.net.tick().unwrap();
        let t4 = Instant::now();
        t_recv += (t1 - t0).as_secs_f64() * 1000.0;
        t_frame += (t2 - t1).as_secs_f64() * 1000.0;
        t_send += (t3 - t2).as_secs_f64() * 1000.0;
        t_tick += (t4 - t3).as_secs_f64() * 1000.0;
        let after = b.game.player().body.pos;
        let delta = (after - before).with_y(0.0).length();
        moved_total += delta;
        max_step = max_step.max(delta);
        prev = after;
    }
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let end_ms = b.net.virtual_clock_ms().unwrap();
    let wall = start_wall.elapsed();
    let game_ms = end_ms - start_ms;
    let speedup = (game_ms as f64 / 1000.0) / wall.as_secs_f64().max(1e-9);
    eprintln!(
        "virtual_clock benchmark: game_ms={game_ms}, wall_ms={:.2}, speedup={speedup:.2}x, moved={moved_total:.2}m (recv={t_recv:.1}ms frame={t_frame:.1}ms send={t_send:.1}ms tick={t_tick:.1}ms)",
        wall.as_secs_f64() * 1000.0
    );

    assert_eq!(game_ms, (FRAMES as u64) * 50);
    assert!(
        !pulled,
        "合法 50ms 游戏步不应被拉回（max_step={max_step:.3}）"
    );
    assert!(
        moved_total > 20.0,
        "应实际完成持续步行位移：{moved_total:.2}m"
    );
    // debug 未优化下纯 `auth.tick()` 约 7.8ms/拍（理论上限 ~6.4x），20x 硬阈值仅在 release 下断言。
    let min_speedup = if cfg!(debug_assertions) { 1.5 } else { 20.0 };
    assert!(
        speedup > min_speedup,
        "虚拟时钟加速比应超过 {min_speedup}x，实测 {speedup:.2}x（wall={wall:?}）"
    );
}

#[test]
fn virtual_clock_still_rejects_illegal_overspeed() {
    let World {
        bench: mut b,
        _tmp,
        dir: _,
    } = world(2492);
    // 在前方铺一段无障碍走廊，确保回拉仅由服务端速度预算触发而非撞墙。
    for dx in 0..=12 {
        for dy in 0..3 {
            b.set([dx, dy, 0], "base:air").unwrap();
        }
        b.set([dx, -1, 0], "base:stone").unwrap();
    }
    b.net.enable_virtual_clock();
    step_virtual(&mut b, &FrameInput::default());
    b.net.receive(&mut b.game, &b.items, &mut b.inv);
    let origin = b.game.player().body.pos;

    // 单帧 50ms 非法水平位移 12 格（240 格/秒），远超生存速度上限与最大累计信用。
    b.game.player_mut().body.pos.x = origin.x + 12.0;
    // 连续推进数拍：首回执触发重走，次拍因仍在 1500ms 窗口内二次被拒后直接钉回服务端承认位置。
    for _ in 0..3 {
        b.net.send(&mut b.game, DT);
        b.net.tick().unwrap();
        b.net.receive(&mut b.game, &b.items, &mut b.inv);
        let mut survival = Survival {
            inv: &mut b.inv,
            items: &b.items,
            mode: b.mode,
        };
        b.game.frame_with(&FrameInput::default(), DT, &mut survival);
    }

    let after = b.game.player().body.pos;
    assert!(
        (after.x - origin.x).abs() < 1.0,
        "非法超速位移未被服务端拒绝：origin={origin}, after={after}"
    );
}
