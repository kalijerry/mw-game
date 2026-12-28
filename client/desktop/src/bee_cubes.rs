//! 野蜂巢边上飞着的蜜蜂：几块小方块拼一只，绕着巢打转。纯画面，收走蜂巢就跟着没了。

use mw_play::VoxelGame;
use mw_scene::scene::Cube;
use mw_world::Coord;
use std::f64::consts::TAU;

/// 一处蜂巢几只。
const BEES: u32 = 6;
/// 整只按样子尺寸缩多少。
const SIZE: f32 = 0.8;
const YELLOW: u32 = 0xf2b51d;
const DARK: u32 = 0x2b2118;
const WING: u32 = 0xdfeaf2;

pub(crate) fn nearby_bees(game: &mut VoxelGame) -> Vec<Cube> {
    let ms = game.flow_clock_ms();
    let hives = game.wild_hives();
    hives.iter().flat_map(|&at| swarm(at, ms)).collect()
}

/// 一处蜂巢的一群。位置只由巢的格子和画面时刻决定。
fn swarm(cell: [Coord; 3], ms: u64) -> impl Iterator<Item = Cube> {
    let seed = cell
        .iter()
        .fold(0u64, |h, &v| (h ^ v as u64).wrapping_mul(0x100_0000_01b3));
    (0..BEES).flat_map(move |i| {
        let roll = |k: u32| {
            let x = seed.wrapping_add(u64::from(i * 8 + k).wrapping_mul(0x9e37_79b9_7f4a_7c15));
            (x.wrapping_mul(0xbf58_476d_1ce4_e5b9) >> 40) as f64 / f64::from(1u32 << 24)
        };
        let now = path(cell, roll, ms);
        let next = path(cell, roll, ms + 60);
        let ahead = [next[0] - now[0], next[2] - now[2]];
        // 翅膀上下两个姿势来回换。
        let up = (ms / 45 + u64::from(i)).is_multiple_of(2);
        bee(now, ahead, up)
    })
}

/// 绕巢的一条不太规整的圈：半径、快慢、高低和方向各不相同。
fn path(cell: [Coord; 3], roll: impl Fn(u32) -> f64, ms: u64) -> [f64; 3] {
    let t = ms as f64 / 1000.;
    let way = if roll(0) < 0.5 { -1. } else { 1. };
    let turn = way * t * (1.6 + 1.4 * roll(1)) + TAU * roll(2);
    let reach = 0.55 + 0.5 * roll(3) + 0.15 * (t * 2.3 + TAU * roll(4)).sin();
    let height = 0.3 + 0.55 * roll(5) + 0.18 * (t * 3.1 + TAU * roll(6)).sin();
    [
        cell[0] as f64 + 0.5 + reach * turn.cos(),
        cell[1] as f64 + height,
        cell[2] as f64 + 0.5 + reach * turn.sin(),
    ]
}

/// 身子黄黑相间，前头一个黑脑袋，背上一对翅膀。朝向取前进方向里大的那一轴。
fn bee(at: [f64; 3], [dx, dz]: [f64; 2], up: bool) -> [Cube; 6] {
    let along_x = dx.abs() >= dz.abs();
    let sign = if if along_x { dx } else { dz } < 0. {
        -1.
    } else {
        1.
    };
    // `long` 沿身子朝前，`side` 横着。
    let part = |long: f32, y: f32, side: f32, size: [f32; 3], color: u32| {
        let [len, tall, wide] = size.map(|v| v * SIZE);
        let [long, y, side] = [long, y, side].map(|v| v * SIZE);
        let (off, size) = if along_x {
            ([long * sign, y, side], [len, tall, wide])
        } else {
            ([side, y, long * sign], [wide, tall, len])
        };
        Cube {
            center: [0, 1, 2].map(|i| at[i] + f64::from(off[i])),
            size,
            color,
            glow: 0.2,
        }
    };
    let (lift, spread) = if up { (0.085, 0.065) } else { (0.055, 0.095) };
    [
        part(0.065, 0.0, 0.0, [0.05, 0.08, 0.08], DARK),
        part(0.02, 0.0, 0.0, [0.04, 0.1, 0.1], YELLOW),
        part(-0.02, 0.0, 0.0, [0.04, 0.102, 0.102], DARK),
        part(-0.063, 0.0, 0.0, [0.046, 0.09, 0.09], YELLOW),
        part(0.0, lift, spread, [0.065, 0.012, 0.08], WING),
        part(0.0, lift, -spread, [0.065, 0.012, 0.08], WING),
    ]
}

#[cfg(test)]
mod tests {
    use super::swarm;

    #[test]
    fn bees_stay_near_their_hive_and_keep_moving() {
        let cell = [100_000_000_000, 64, -7];
        let at = |ms| swarm(cell, ms).map(|c| c.center).collect::<Vec<_>>();
        for ms in [0, 5_000, 3_600_000] {
            for p in at(ms) {
                assert!((p[0] - cell[0] as f64 - 0.5).abs() < 1.5, "{p:?}");
                assert!((p[1] - 64.5).abs() < 1.0, "{p:?}");
                assert!((p[2] + 6.5).abs() < 1.5, "{p:?}");
            }
        }
        assert_ne!(at(0), at(100));
    }
}
