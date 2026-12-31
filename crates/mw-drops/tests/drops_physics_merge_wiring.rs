//! `mw-drops` 接线集成测试：覆盖 `drops`、`merge`、`collect`、`fluid`、`motion_state` 与 `physics`。

use mw_coord::Coord;
use mw_drops::{
    DropEnv, DropLocation, Drops, Field, FrameSample, MaterialDef, MaterialId,
    MaterialPairOverride, FLAG_BOUNCED, FLAG_IN_FLUID, FLAG_MERGED, FLAG_ON_GROUND, FLAG_SLEEPING,
    RADIUS,
};
use mw_physics::FIXED_DT;

const R: f64 = RADIUS as f64;
const DT: f32 = FIXED_DT as f32;
const SOURCE_H: f64 = 0.875;

fn stack_16(_: u32) -> u32 {
    16
}
fn stack_64(_: u32) -> u32 {
    64
}

struct ArenaField {
    floor_y: Coord,
    wet_range: Option<(Coord, Coord)>,
    flow: [f32; 2],
}

impl ArenaField {
    fn dry(floor_y: Coord) -> Self {
        Self {
            floor_y,
            wet_range: None,
            flow: [0.0; 2],
        }
    }
    fn pool(floor_y: Coord, top_y: Coord, flow: [f32; 2]) -> Self {
        Self {
            floor_y,
            wet_range: Some((floor_y, top_y)),
            flow,
        }
    }
}

impl Field for ArenaField {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        cell[1] < self.floor_y
    }
    fn wet(&self, cell: [Coord; 3]) -> bool {
        self.wet_range
            .is_some_and(|(lo, hi)| cell[1] >= lo && cell[1] <= hi)
    }
    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        self.flow
    }
    fn fluid_surface_y(&self, cell: [Coord; 3]) -> Option<f64> {
        let (_, hi) = self.wet_range?;
        self.wet(cell)
            .then_some(cell[1] as f64 + if cell[1] < hi { 1.0 } else { SOURCE_H })
    }
    fn material_id(&self, _cell: [Coord; 3]) -> MaterialId {
        MaterialId("base:plain".to_owned())
    }
    fn material(&self, _cell: [Coord; 3]) -> MaterialDef {
        MaterialDef {
            static_friction: 0.9,
            kinetic_friction: 0.75,
            restitution: 0.0,
        }
    }
}

fn total_count(drops: &Drops, item: u32) -> u32 {
    drops
        .iter()
        .filter(|d| d.item == item)
        .map(|d| d.count)
        .sum()
}

#[test]
fn merge_collect_and_chunk_filter_conserve_items_and_events() {
    let field = ArenaField::dry(0);
    let overworld = DropLocation::overworld();
    let mut drops = Drops::new();
    // 活跃区块 (0,0,0) 内三堆同种物品合并（上限 16）：10+9+5 = 24 -> (16, 8)
    let a = drops.spawn([0.5, R, 0.5], [0.0; 3], 7, 10, 0.1).unwrap();
    let b = drops.spawn([0.6, R, 0.5], [0.0; 3], 7, 9, 0.4).unwrap();
    let c = drops.spawn([0.7, R, 0.5], [0.0; 3], 7, 5, 0.0).unwrap();
    // 非活跃区块 (1,0,0) 内两堆保持冻结，不合并、不老化。
    let f1 = drops.spawn([16.5, R, 0.5], [0.0; 3], 7, 6, 0.5).unwrap();
    let f2 = drops.spawn([16.6, R, 0.5], [0.0; 3], 7, 4, 0.2).unwrap();

    let env = DropEnv::overworld(drops.params.gravity, drops.params.terminal);
    drops.tick_in_chunks(&overworld, DT, &env, &field, &stack_16, &|c| c[0] == 0);

    assert_eq!(total_count(&drops, 7), 34);
    let events = drops.drain_merged();
    assert_eq!(events.iter().map(|e| e.count).sum::<u32>(), 11);
    assert_ne!(drops.motion_state(a).flags & FLAG_MERGED, 0);
    assert_eq!(drops.get(a).unwrap().count, 16);
    assert_eq!(drops.get(b).unwrap().count, 8);
    assert!(drops.get(c).is_none());
    assert!((drops.get(a).unwrap().delay - (0.4 - DT)).abs() < 1e-4);
    assert_eq!(drops.get(f1).unwrap().age, 0.0);
    assert_eq!(drops.get(f2).unwrap().age, 0.0);
    assert_eq!(drops.get(f1).unwrap().count, 6);
    assert_eq!(drops.get(f2).unwrap().count, 4);

    drops.clear_step_pulses();
    assert_eq!(drops.motion_state(a).flags & FLAG_MERGED, 0);

    let mut picked_total = 0u32;
    let player = [0.5, R, 2.2];
    for _ in 0..180 {
        drops.tick_in_chunks(&overworld, DT, &env, &field, &stack_16, &|c| c[0] == 0);
        drops.attract_in_radius(&overworld, player, DT, 3.0, &|_, _, _| true);
        let _ = drops.pickup_in(&overworld, player, &mut |_, n| {
            let take = n.min(7);
            picked_total += take;
            n - take
        });
    }
    assert_eq!(picked_total, 24);
    assert_eq!(total_count(&drops, 7), 10);
}

#[test]
fn deep_fluid_buoyancy_wakes_sleeping_drop_and_settles_on_surface() {
    let mut pool = ArenaField::pool(0, 2, [0.5, -0.25]);
    pool.wet_range = None;

    let mut drops = Drops::new();
    let id = drops.spawn([0.5, R, 0.5], [0.0; 3], 3, 2, 0.0).unwrap();
    for _ in 0..18 {
        drops.tick(DT, &pool, &stack_64);
    }
    assert_ne!(drops.motion_state(id).flags & FLAG_SLEEPING, 0);
    assert_ne!(drops.motion_state(id).flags & FLAG_ON_GROUND, 0);

    pool.wet_range = Some((0, 2));
    drops.tick(DT, &pool, &stack_64);
    let st = drops.motion_state(id);
    assert_ne!(st.flags & FLAG_IN_FLUID, 0);
    assert_eq!(st.flags & (FLAG_SLEEPING | FLAG_ON_GROUND), 0);
    assert_eq!(st.rest_steps, 0);

    for _ in 0..720 {
        drops.tick(DT, &pool, &stack_64);
    }
    let floated = drops.get(id).unwrap();
    assert!((floated.pos[1] - (2.0 + SOURCE_H)).abs() < 0.05);
    assert!(floated.vel[0] > 0.35 && floated.vel[2] < -0.15);
    assert_ne!(drops.motion_state(id).flags & FLAG_IN_FLUID, 0);
}

#[test]
fn material_override_and_bytes_roundtrip_reset_runtime_flags() {
    let plain = ArenaField::dry(0);
    let make_env = |restitution: f32| {
        DropEnv::base_overworld().with_overrides(vec![MaterialPairOverride {
            pair: (
                MaterialId("base:drop".to_owned()),
                MaterialId("base:plain".to_owned()),
            ),
            effective: MaterialDef {
                static_friction: 0.5,
                kinetic_friction: 0.4,
                restitution,
            },
            source_pack: "test:wiring".to_owned(),
        }])
    };
    let bouncy_env = make_env(0.85);
    let plain_env = make_env(0.0);

    let mut d_bouncy = Drops::new();
    let id_b = d_bouncy
        .spawn([0.5, R + 0.02, 0.5], [0.0, -10.0, 0.0], 1, 1, 0.0)
        .unwrap();
    d_bouncy.tick_with_env(DT, &bouncy_env, &plain, &stack_64);
    let mut d_plain = Drops::new();
    let id_p = d_plain
        .spawn([0.5, R + 0.02, 0.5], [0.0, -10.0, 0.0], 1, 1, 0.0)
        .unwrap();
    d_plain.tick_with_env(DT, &plain_env, &plain, &stack_64);
    assert!(d_bouncy.get(id_b).unwrap().vel[1] > d_plain.get(id_p).unwrap().vel[1]);
    assert_ne!(d_bouncy.motion_state(id_b).flags & FLAG_BOUNCED, 0);

    let deck = DropLocation::in_space("base:overworld", 99);
    let mut saved_src = Drops::new();
    let ow_id = saved_src
        .spawn_with([1.5, R, 2.5], [0.0; 3], 5, 11, 4, 0.25)
        .unwrap();
    let sp_vel = [0.5, 0.0, -0.5];
    let sp_id = saved_src
        .spawn_with_in(deck.clone(), [3.5, 1.25, -4.5], sp_vel, 6, 22, 8, 0.0)
        .unwrap();
    for _ in 0..18 {
        saved_src.tick(DT, &plain, &stack_64);
    }
    assert_ne!(saved_src.motion_state(ow_id).flags & FLAG_SLEEPING, 0);

    let raw = saved_src.to_bytes();
    let mut restored = Drops::new();
    restored.restore(&raw).unwrap();
    assert_eq!(restored.to_bytes(), raw);
    assert_eq!(restored.next_id(), saved_src.next_id());
    assert_eq!(restored.get(ow_id), saved_src.get(ow_id));
    assert_eq!(restored.get(sp_id), saved_src.get(sp_id));
    assert_eq!(restored.data_of(ow_id), 11);
    assert_eq!(restored.data_of(sp_id), 22);
    assert_eq!(restored.location_of(sp_id), deck);
    assert_eq!(restored.motion_state(ow_id).flags, 0);
    assert!(restored.drain_merged().is_empty());
}

#[test]
fn deterministic_replay_and_coarse_fine_step_convergence() {
    let field = ArenaField::pool(0, 0, [0.6, 0.2]);
    let run = |dt: f32, steps: usize| {
        let mut d = Drops::new();
        d.scatter([0.5, 2.5, 0.5], 4, 100, 64, 0.1);
        for _ in 0..steps {
            d.tick(dt, &field, &stack_64);
        }
        let merged = d.drain_merged();
        (d.to_bytes(), d, merged)
    };

    let (bytes_a, _, merged_a) = run(DT, 120);
    let (bytes_b, _, merged_b) = run(DT, 120);
    assert_eq!(bytes_a, bytes_b);
    assert_eq!(merged_a, merged_b);

    let (_, fine, _) = run(1.0 / 120.0, 120);
    let (_, coarse, _) = run(1.0 / 60.0, 60);
    assert_eq!(total_count(&fine, 4), 100);
    assert_eq!(total_count(&coarse, 4), 100);
    for (fa, ca) in fine.iter().zip(coarse.iter()) {
        assert_eq!((fa.id, fa.count), (ca.id, ca.count));
        for k in 0..3 {
            assert!((fa.pos[k] - ca.pos[k]).abs() < 0.08);
        }
    }
}

#[test]
fn far_negative_coord_fluid_merge_chunk_and_codec_wiring() {
    assert_eq!(size_of::<Coord>(), 8);
    let far: Coord = -99_900_000_000;
    let base = far as f64;
    let field = ArenaField::pool(0, 0, [0.4, 0.0]);
    let loc = DropLocation::overworld();
    let env = DropEnv::vacuum(FrameSample::stationary(0, [0.0, -20.0, 0.0]));
    let chunk_x = far.div_euclid(16);

    let mut drops = Drops::new();
    let id1 = drops
        .spawn_with([base + 0.5, 0.5, base + 0.5], [0.0; 3], 9, 3, 5, 0.0)
        .unwrap();
    let id2 = drops
        .spawn_with([base + 0.7, 0.5, base + 0.5], [0.0; 3], 9, 3, 7, 0.0)
        .unwrap();
    drops.tick_in_chunks(&loc, DT, &env, &field, &stack_64, &|c| c[0] == chunk_x);
    assert_eq!(drops.get(id1).unwrap().count, 12);
    assert!(drops.get(id2).is_none());
    assert_eq!(drops.data_of(id1), 3);

    let raw = drops.to_bytes();
    let mut restored = Drops::new();
    restored.restore(&raw).unwrap();
    assert_eq!(restored.get(id1).unwrap().pos, drops.get(id1).unwrap().pos);
    assert_eq!(restored.data_of(id1), 3);
    let got = restored.pickup_in(&loc, [base + 0.5, 0.5, base + 0.5], &mut |_, _| 0);
    assert_eq!(got, vec![(9, 12)]);
    assert!(restored.is_empty());
}
