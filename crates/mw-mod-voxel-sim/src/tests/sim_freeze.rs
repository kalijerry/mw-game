//! 模拟距离冻结与恢复：范围外流体/下落/支撑待查项保留在队列中，重新进入后继续按游戏时间推进。

use super::*;
use crate::PhysicsState;
use std::collections::BTreeSet;

#[test]
fn frozen_chunk_preserves_fluid_gravity_and_support_queues_and_resumes() {
    let mut host = Host::new();
    let water_pos = [0, 0, 0];
    let sand_pos = [4, 2, 0];
    let flower_pos = [8, 1, 0];
    host.put(water_pos, host.source());
    host.put(sand_pos, host.sand);
    host.put([8, 0, 0], STONE);
    host.put(flower_pos, host.flower);
    host.put([8, 0, 0], air());

    let mut state = PhysicsState::at(0);
    state.notify_changed_many(&host, &[water_pos, sand_pos, [8, 0, 0], flower_pos]);
    let before_fluid = state.pending_fluid();
    let before_grav = state.pending_gravity();
    let before_sup = state.pending_support();
    assert!(before_fluid > 0 && before_grav > 0 && before_sup > 0);

    // 仅激活远离目标的区块 [1, 0, 0]：目标区块 [0, 0, 0] 的待查项不得被丢弃或结算。
    let away = BTreeSet::from([[1, 0, 0]]);
    for step in 1..=10 {
        let p = state.advance_in(&host, step * 100, Some(&away));
        assert!(p.sets.is_empty(), "冻结区块不得产出写入");
        assert!(p.broke.is_empty());
    }
    assert_eq!(state.pending_fluid(), before_fluid);
    assert_eq!(state.pending_gravity(), before_grav);
    assert_eq!(state.pending_support(), before_sup);
    assert_eq!(host.get(sand_pos), host.sand);
    assert_eq!(host.get(flower_pos), host.flower);

    // 目标区块重新进入模拟范围后，队列按游戏时间衔接推进并完成下落/扩散/破坏。
    let near = BTreeSet::from([[0, 0, 0]]);
    for step in 11..=20 {
        let p = state.advance_in(&host, step * 100, Some(&near));
        host.apply(&p);
    }
    assert_ne!(host.get(sand_pos), host.sand, "沙块恢复后应落下");
    assert_eq!(host.get(flower_pos), air(), "失支植物恢复后应被破坏");
    assert_eq!(
        host.get([1, 0, 0]),
        host.reg.fluid_block(host.water, 7).unwrap()
    );
}

/// 简单的伪随机数，只求每次一样。
fn roll(seed: &mut u64, n: u64) -> u64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
    (*seed >> 33) % n
}

/// 范围外的格子收在一边只是省时间：和每步都把全部格子放回去重新整理相比，
/// 每步的结果和存档字节都一样。范围来回换，途中不断有新的改动，两种下落模式、
/// 三个重力方向都走一遍。
#[test]
fn setting_far_cells_aside_never_changes_a_result() {
    for (case, down) in [[0., -9.8, 0.], [0., 9.8, 0.], [9.8, 0., 0.]]
        .into_iter()
        .enumerate()
    {
        for mode in [crate::FallMode::Grid, crate::FallMode::Bodies] {
            let mut seed = 77 + case as u64;
            let mut host = Host::new();
            let mut fast = PhysicsState::at(0);
            fast.set_gravity(down);
            fast.set_fall_mode(mode);
            let mut plain = fast.clone();
            let (mut moved, mut aside) = (0, 0);
            for step in 1..=120_u64 {
                let mut touched = Vec::new();
                for _ in 0..12 {
                    let [x, z] = [(); 2].map(|()| roll(&mut seed, 48) as i32 - 16);
                    let at = [coord(x), coord(roll(&mut seed, 14) as i32), coord(z)];
                    let block = [host.sand, host.sand, host.flower, STONE, air()]
                        [roll(&mut seed, 5) as usize];
                    host.put(at, block);
                    touched.push(at);
                }
                fast.notify_changed_many(&host, &touched);
                plain.notify_changed_many(&host, &touched);
                let active: BTreeSet<Pos> = (0..roll(&mut seed, 4))
                    .map(|_| [(); 2].map(|()| coord(roll(&mut seed, 3) as i32 - 1)))
                    .map(|[x, z]| [x, 0, z])
                    .collect();
                if step % 9 == 0 {
                    let gone = [[coord(1), 0, coord(-1)]];
                    fast.forget_chunks(&gone);
                    plain.forget_chunks(&gone);
                }
                plain.fall.gravity.wake(None);
                plain.fall.support.wake(None);
                let a = fast.advance_in(&host, step * 100, Some(&active));
                let b = plain.advance_in(&host, step * 100, Some(&active));
                assert_eq!((&a.sets, &a.broke, &a.loose), (&b.sets, &b.broke, &b.loose));
                assert_eq!(a.wakes, b.wakes);
                assert_eq!(
                    crate::encode_v1(&fast),
                    crate::encode_v1(&plain),
                    "第 {step} 步"
                );
                moved += a.sets.len() + a.loose.len();
                aside += fast.pending_gravity() + fast.pending_support();
                host.apply(&a);
            }
            assert!(moved > 100 && aside > 1000, "场景太安静：{moved}、{aside}");
        }
    }
}
