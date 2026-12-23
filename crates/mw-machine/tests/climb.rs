//! 机器上的梯子和平台真的能用：放一个玩家大小的身体，照玩家的走法爬上去、走过去。

use glam::Vec3;
use mw_machine::machine_bodies::{hulls, register_hulls};
use mw_player::body::Body;
use mw_player::{MoveInput, PlayerConfig, WorldView};
use mw_world::body::{cells_of, mend, turned};
use mw_world::*;

struct Yard {
    reg: Registry,
    world: World,
    cfg: PlayerConfig,
}

impl Yard {
    /// 一片空地，主格放在原点。
    fn new() -> Self {
        let mut reg = Registry::new();
        reg.register(BlockDef::solid("base:stone", 1)).unwrap();
        register_hulls(&mut reg).unwrap();
        Self {
            reg,
            world: World::new(),
            cfg: PlayerConfig::default(),
        }
    }

    fn put(&mut self, name: &str, turn: u8) {
        self.world = World::new();
        let stone = self.reg.lookup("base:stone").unwrap();
        for x in -4..4 {
            for z in -4..4 {
                self.world
                    .insert_chunk(ChunkPos::new(x, -1, z), Chunk::filled(stone));
                for y in 0..3 {
                    self.world
                        .insert_chunk(ChunkPos::new(x, y, z), Chunk::default());
                }
            }
        }
        self.world.drain_events();
        let first = self.reg.lookup(&format!("base:{name}")).unwrap();
        let block = BlockId(first.0 + u32::from(turn));
        self.world
            .set_block_with(BlockPos::new(0, 0, 0), block, &self.reg);
        loop {
            let events = self.world.drain_events();
            if events.is_empty() {
                break;
            }
            assert!(mend(&mut self.world, &self.reg, &events).is_empty());
        }
    }

    /// 朝 `way`（弧度，0 朝北）走 `seconds` 秒。
    fn walk(&self, body: &mut Body, way: f32, input: MoveInput, seconds: f32) {
        let view = WorldView::new(&self.world, &self.reg);
        let dt = 1. / self.cfg.tick_hz;
        for _ in 0..(seconds / dt) as u32 {
            body.step(&view, &self.cfg, way, &input, dt);
        }
    }
}

const AHEAD: MoveInput = MoveInput {
    forward: 1.,
    right: 0.,
    jump: false,
    sneak: false,
    sprint: false,
};

/// 造型坐标（朝北，西下北角起，1/16 格）换成主格在原点、转到 `turn` 的位置。
fn spot(name: &str, turn: u8, [x, y, z]: [f32; 3]) -> Vec3 {
    let hull = hulls().iter().find(|h| h.block == name).unwrap();
    let home = hull.home();
    let (x, z) = (x / 16. - home[0] as f32 - 0.5, z / 16. - 0.5);
    let (x, z) = match turn {
        0 => (x, z),
        1 => (-z, x),
        2 => (-x, -z),
        _ => (z, -x),
    };
    Vec3::new(x + 0.5, y / 16., z + 0.5)
}

#[test]
fn the_polymer_reactor_is_climbed_circled_and_walked_under() {
    const NAME: &str = "refinery_polymerizer_t4";
    let mut yard = Yard::new();
    for turn in 0..4u8 {
        yard.put(NAME, turn);
        let south = std::f32::consts::PI + std::f32::consts::FRAC_PI_2 * f32::from(turn);
        // 从支腿和下料管之间走到釜底下。
        let mut under = Body::new(spot(NAME, turn, [32., 8., -8.]), &yard.cfg);
        yard.walk(&mut under, south, AHEAD, 1.5);
        let gone = (under.pos.as_vec3() - spot(NAME, turn, [32., 0., -8.])).length();
        assert!(
            gone > 5. && under.pos.as_vec3().y < 1.,
            "朝向 {turn} 停在 {}",
            under.pos.as_vec3()
        );
        let mut body = Body::new(spot(NAME, turn, [52., 8., -8.]), &yard.cfg);
        yard.walk(&mut body, south, AHEAD, 0.6);
        yard.walk(&mut body, south, AHEAD, 4.);
        let deck = 114. / 16.;
        assert!(
            (body.pos.as_vec3().y - deck).abs() < 0.02,
            "朝向 {turn} 停在 {}",
            body.pos.as_vec3()
        );
        // 贴着护栏里面绕一圈，掉不下去，也没有卡住。
        let centre = spot(NAME, turn, [52., 114., 60.]);
        let around = |p: Vec3| (p.z - centre.z).atan2(p.x - centre.x);
        let (mut last, mut gone) = (around(body.pos.as_vec3()), 0.);
        for _ in 0..240 {
            let out = Vec3::new(
                body.pos.as_vec3().x - centre.x,
                0.,
                body.pos.as_vec3().z - centre.z,
            );
            let a = around(body.pos.as_vec3());
            // 沿圆周走，离得太近就往外偏，太远往里偏。
            let lean = (out.length() - 38.6 / 16.) * 1.5;
            let dir = Vec3::new(-a.sin(), 0., a.cos()) - out.normalize() * lean;
            yard.walk(&mut body, dir.x.atan2(-dir.z), AHEAD, 0.05);
            let now = around(body.pos.as_vec3());
            let step = (now - last + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU);
            gone += step - std::f32::consts::PI;
            last = now;
            assert!(
                (body.pos.as_vec3().y - deck).abs() < 0.02,
                "走到 {} 掉下去了",
                body.pos.as_vec3()
            );
        }
        assert!(gone > std::f32::consts::TAU, "只走了 {gone} 弧度");
        // 往护栏上撞，出不去。
        let east = std::f32::consts::FRAC_PI_2;
        yard.walk(&mut body, east, AHEAD, 2.);
        assert!((body.pos.as_vec3().y - deck).abs() < 0.02, "护栏没挡住");
    }
}

#[test]
fn every_cell_of_a_machine_turns_with_it() {
    let yard = {
        let mut y = Yard::new();
        y.put("refinery_polymerizer_t4", 0);
        y
    };
    let first = yard.reg.lookup("base:refinery_polymerizer_t4").unwrap();
    let north: Vec<_> = cells_of(&yard.reg, BlockPos::new(0, 0, 0), first).collect();
    for turn in 1..4 {
        let block = BlockId(first.0 + turn);
        let hull = |id: BlockId| yard.reg.def(id).unwrap().hull.clone().unwrap();
        for at in &north {
            let off = [at.x, at.y, at.z];
            let (a, b) = (
                hull(first).solid(off),
                hull(block).solid(turned(off, turn as u8)),
            );
            let volume = |b: &[state::Aabb]| -> u32 {
                b.iter()
                    .map(|b| {
                        (0..3)
                            .map(|i| u32::from(b.max[i] - b.min[i]))
                            .product::<u32>()
                    })
                    .sum()
            };
            assert_eq!((a.len(), volume(&a)), (b.len(), volume(&b)), "{off:?}");
        }
    }
}
