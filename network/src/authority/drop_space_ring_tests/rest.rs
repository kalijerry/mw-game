//! #2948 大环上的掉落物落地后会被摩擦停住，不会越滑越快：内甲板上和挖出的坑里都逐秒核对。
use mw_mod_drops::{
    DropEnv, DropLocation, DropsSnapshot, Field, HostDrops, SpaceResolver, DROPS_ID,
};
use mw_motion::{Drive, Quat, Seat, Time};
use mw_ring::RingShape;
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_space::Grid;
use mw_space_walk::Ring;
use mw_world::Coord;
use std::sync::Arc;

/// 内甲板；`pit` 时第 0 列、第 10 行挖掉一格。
struct Floor {
    pit: bool,
}

impl Field for Floor {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        cell[1] <= -1 && !(self.pit && cell == [0, -1, 10])
    }
    fn wet(&self, _cell: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

struct Deck {
    pit: bool,
}

impl SpaceResolver for Deck {
    fn resolve(&self, _loc: &DropLocation, now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        let shape = RingShape::legacy();
        let ring = Ring {
            seat: Seat {
                at: [0.0; 3],
                turn: Quat::IDENTITY,
            },
            drive: Drive::steady(0, 0.0, 1.0 / 15.0),
        };
        let time = Time::from_ms(i64::try_from(now_ms).ok()?);
        let (_, sample) = ring.frame_sample_for(shape, time, [0.0; 3])?;
        let env = DropEnv::vacuum(sample).with_grid(Grid::Ring(shape));
        Some((Arc::new(Floor { pit: self.pit }), env))
    }
}

/// 生成一堆掉落物，返回第 0 到 15 秒各一次的位置和速度。
fn watch(pit: bool, payload: &str) -> Vec<([f64; 3], [f32; 3])> {
    let mut modules = ModuleSet::new();
    modules.add(HostDrops::new(true, None).with_space_resolver(Arc::new(Deck { pit })));
    let mut world = modules
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: payload.as_bytes().to_vec(),
        })
        .unwrap();
    (0..=15)
        .map(|sec| {
            for _ in 0..if sec == 0 { 0 } else { 20 } {
                world.advance(50).unwrap();
            }
            let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
            assert_eq!(snap.drops.len(), 1, "sec={sec}: 应有 1 个掉落物");
            (snap.drops[0].pos, snap.drops[0].vel)
        })
        .collect()
}

fn assert_at_rest(samples: &[([f64; 3], [f32; 3])], floors: &[f64]) {
    let [p0, p2, p15] = [0, 2, 15].map(|i| samples[i].0);
    let v2 = samples[2].1;
    for (sec, &(p, _)) in samples.iter().enumerate().skip(1) {
        let grounded = floors.iter().any(|y| (p[1] - y).abs() < 0.05);
        assert!(grounded, "sec={sec}: y={} 未贴地", p[1]);
    }
    assert!(
        v2[0].abs() < 1e-2 && v2[2].abs() < 1e-2,
        "落地 2s 后速度未归零: vel={v2:?}"
    );
    let slid = (p15[0] - p2[0]).hypot(p15[2] - p2[2]);
    assert!(
        slid < 0.01,
        "落地 2s 后仍在滑行: dist={slid:.4}, p2={p2:?}, p15={p15:?}"
    );
    let total = (p15[0] - p0[0]).hypot(p15[2] - p0[2]);
    assert!(
        total <= 2.0,
        "15s 内累计位移过大: dist={total:.4}, p0={p0:?}, p15={p15:?}"
    );
}

#[test]
fn ring_drop_on_intact_deck_stops_sliding() {
    let samples = watch(
        false,
        "spawn_in 500 500 10500 0 0 0 0 1 0 base:overworld 1 42 space:42",
    );
    assert_at_rest(&samples, &[0.125]);
}

#[test]
fn ring_drop_in_a_dug_pit_comes_to_rest() {
    let samples = watch(
        true,
        "spawn_in 500 -500 10500 1000 0 1000 0 1 0 base:overworld 1 42 space:42",
    );
    assert_at_rest(&samples, &[0.125, -0.875]);
}
