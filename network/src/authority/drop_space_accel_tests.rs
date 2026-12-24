//! #2677 服务端附着空间掉落物参考系加速度、旋转站欧拉项与锚点重置测试。
use super::block_table::BlockTable;
use super::decks::Decks;
use super::drop_space::ServerSpaceDrops;
use mw_coord::coord;
use mw_fleet::{Controls, UniformGravity};
use mw_mod_drops::{
    DropEnv, DropLocation, DropsSnapshot, Field, HostDrops, SpaceResolver, DROPS_ID,
};
use mw_motion::{Drive, Quat, Seat, Time};
use mw_physics::{drive_deriv, FrameSample, MaterialDef, MaterialId};
use mw_runtime::{ModuleSet, RawCmd, WorldConfig};
use mw_space_walk::Ring;
use mw_world::{BlockPos, Coord, NameTable};
use std::f64::consts::TAU;
use std::sync::Arc;

mod motion;
mod server_space_drops_linear_cabin_4_holds_and_8_slips_ops;

const DROP_RADIUS: f32 = 0.125;

struct DeckField {
    mat: MaterialDef,
    wall_x: Option<i32>,
}

impl Field for DeckField {
    fn solid(&self, cell: [Coord; 3]) -> bool {
        match self.wall_x {
            Some(wx) => cell[0] >= coord(wx),
            None => cell[1] <= -1,
        }
    }

    fn wet(&self, _cell: [Coord; 3]) -> bool {
        false
    }

    fn flow(&self, _cell: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }

    fn material_id(&self, _cell: [Coord; 3]) -> MaterialId {
        MaterialId("base:test_deck".into())
    }

    fn material(&self, _cell: [Coord; 3]) -> MaterialDef {
        self.mat
    }
}

/// 将 `ServerSpaceDrops`（或显式样本）与测试摩擦面组合，经真实 `DropsSystem` 120 Hz 推进。
struct FixedSampleResolver {
    sample: FrameSample,
    mat: MaterialDef,
    wall_x: Option<i32>,
}

impl SpaceResolver for FixedSampleResolver {
    fn resolve(&self, _loc: &DropLocation, _now_ms: u64) -> Option<(Arc<dyn Field>, DropEnv)> {
        let field = Arc::new(DeckField {
            mat: self.mat,
            wall_x: self.wall_x,
        });
        let env = DropEnv::vacuum(self.sample)
            .with_drop_material(MaterialId("base:drop_test".into()), self.mat);
        Some((field, env))
    }
}

fn step_drop_in_env(
    sample: FrameSample,
    mat: MaterialDef,
    wall_x: Option<i32>,
    pos_mm: [Coord; 3],
    ticks_50ms: usize,
) -> ([f64; 3], [f32; 3]) {
    let mut modules = ModuleSet::new();
    modules.add(
        HostDrops::new(true, None).with_space_resolver(Arc::new(FixedSampleResolver {
            sample,
            mat,
            wall_x,
        })),
    );
    let mut world = modules
        .build(WorldConfig {
            tick_ms: 50,
            threads: 1,
            ..Default::default()
        })
        .unwrap();
    let payload = format!(
        "spawn_in {} {} {} 0 0 0 0 1 0 base:overworld 1 42 space:42",
        pos_mm[0], pos_mm[1], pos_mm[2]
    );
    world
        .submit(RawCmd {
            target: DROPS_ID.into(),
            player: 1,
            op: 1,
            expected_revision: 0,
            payload: payload.into_bytes(),
        })
        .unwrap();
    for _ in 0..ticks_50ms {
        world.advance(50).unwrap();
    }
    let snap = world.snapshot_of::<DropsSnapshot>(DROPS_ID).unwrap().1;
    let d = &snap.drops[0];
    (d.pos, d.vel)
}

fn car_table() -> (Vec<String>, Arc<BlockTable>) {
    let names: Vec<String> = [
        "base:air",
        "base:stone",
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let table_names = NameTable::from_names(names.clone());
    let items = mw_sandbox::builtin().unwrap().0;
    let table = Arc::new(BlockTable::build(table_names.names(), &items).unwrap());
    (names, table)
}

#[test]
fn server_space_drops_forwards_real_craft_accel_and_resets_cleanly() {
    let (names, table) = car_table();
    let mut decks = Decks::default();
    let g = UniformGravity::with_accel([0.0, -10.0, 0.0]).unwrap();
    let (key, world) = decks.launch_car_for_test(&names, g);
    let resolver = ServerSpaceDrops::default();
    let loc = DropLocation::in_space("base:overworld", key);

    // 首次采样：加速度为零。
    resolver.sync("base:overworld", &decks, &table, 10_000, [loc.clone()]);
    let (_, env0) = resolver.resolve(&loc, 10_000).expect("resolved first");
    assert_eq!(env0.frame.origin_accel_local, [0.0; 3]);
    assert_eq!(env0.frame.spin_accel_local, [0.0; 3]);

    // 加速推进真实物理步，验证 resolve 携带真实的非零线加速度（不读 shown 插值）。
    decks.control_craft_for_test(
        key,
        Controls {
            throttle: 1.0,
            brake: false,
            manned: true,
            ..Controls::default()
        },
    );
    let mut ms = 10_000u64;
    for _ in 0..40 {
        ms += 20;
        decks.step_yard_for_test(&world, ms);
    }
    let expected = decks.craft_sample(key).expect("fleet sample");
    assert!(expected.origin_accel_local.iter().any(|v| v.abs() > 0.1));
    resolver.sync("base:overworld", &decks, &table, ms, [loc.clone()]);
    let (_, env1) = resolver.resolve(&loc, ms).expect("resolved accelerating");
    assert_eq!(env1.frame, expected);

    // 仅推进渲染插值时刻：同步后仍与真实物理步样本一致。
    decks.step_yard_for_test(&world, ms + 5);
    resolver.sync("base:overworld", &decks, &table, ms + 5, [loc.clone()]);
    let (_, env_mid) = resolver.resolve(&loc, ms + 5).expect("resolved mid");
    assert_eq!(env_mid.frame, expected);

    // 重置锚点：同步后线/角加速度归零。
    decks.reset_craft_anchor(key);
    resolver.sync("base:overworld", &decks, &table, ms + 5, [loc.clone()]);
    let (_, env_reset) = resolver.resolve(&loc, ms + 5).expect("resolved reset");
    assert_eq!(env_reset.frame.origin_accel_local, [0.0; 3]);
    assert_eq!(env_reset.frame.spin_accel_local, [0.0; 3]);

    // 冻结再解冻首步：同步后零虚假加速度。
    let empty_world = mw_world::World::new();
    decks.step_yard_for_test(&empty_world, ms + 20);
    resolver.sync("base:overworld", &decks, &table, ms + 20, [loc.clone()]);
    let (_, env_frozen) = resolver.resolve(&loc, ms + 20).expect("resolved frozen");
    assert_eq!(env_frozen.frame.origin_accel_local, [0.0; 3]);

    // 120 Hz 下 `10_820 -> 10_829` 恰好推进 1 个物理步（解冻首步）；`+40` 会推进 2 步并产生真实加速。
    decks.step_yard_for_test(&world, ms + 29);
    resolver.sync("base:overworld", &decks, &table, ms + 29, [loc.clone()]);
    let (_, env_thaw) = resolver.resolve(&loc, ms + 29).expect("resolved thawed");
    assert_eq!(env_thaw.frame.origin_accel_local, [0.0; 3]);

    // 移除空间列表后再同步：resolve 必须返回 None。
    resolver.sync("base:overworld", &decks, &table, ms + 60, []);
    assert!(resolver.resolve(&loc, ms + 60).is_none());
}
