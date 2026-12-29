//! 三档敌舰由游戏已有的载具方块组成。局部船首朝 -z，最低一层是龙骨。
use mw_enemy_ship::Skill;
use mw_fleet::{Kit, CORE, ENGINE, FIN, PROPELLER};
use mw_world::BlockRegistry;
use std::collections::BTreeMap;

const PLANK: &str = "base:planks";
const BALLAST: &str = "base:iron_block";
const RIVETED: &str = "base:iron_hull_riveted";
const WELDED: &str = "base:steel_hull_welded";
const LIGHT_RING: &str = "base:gun_ring_light";
const HEAVY_RING: &str = "base:gun_ring_heavy";
const BARREL: &str = "base:gun_barrel";
const LOADER: &str = "base:gun_loader";
const BRIDGE: [i32; 3] = [0, 4, 2];

type Layout = BTreeMap<[i32; 3], &'static str>;

pub(super) struct Design {
    pub(super) range: i32,
    half: i32,
    beam: i32,
    ballast: i32,
    skill: Skill,
}

impl Design {
    pub(super) fn of(skill: Skill) -> Self {
        let (range, half, beam, ballast) = match skill {
            Skill::Recruit => (36, 6, 3, 2),
            Skill::Regular => (56, 8, 3, 3),
            Skill::Veteran => (78, 10, 4, 5),
        };
        Self {
            range,
            half,
            beam,
            ballast,
            skill,
        }
    }

    pub(super) fn tail(&self) -> i32 {
        self.half + 2 - BRIDGE[2]
    }

    pub(super) fn kit(&self, blocks: &dyn BlockRegistry) -> Option<Kit> {
        let mut layout = self.hull();
        layout.insert([0, 1, self.half - 2], ENGINE);
        layout.insert([0, 0, self.half + 1], PROPELLER);
        layout.insert([0, 0, self.half + 2], FIN);
        layout.insert(BRIDGE, CORE);
        let heavy = self.skill == Skill::Veteran;
        turret(&mut layout, -2, [1, 0], heavy);
        if self.skill != Skill::Recruit {
            turret(&mut layout, 4, [-1, 0], false);
        }
        if heavy {
            turret(&mut layout, 7, [1, 0], false);
        }

        let lookup = |name: &str| {
            blocks
                .lookup(&format!("{name}:south"))
                .or_else(|| blocks.lookup(name))
        };
        Kit::build(layout, BRIDGE, &lookup).ok()
    }

    fn width(&self, z: i32) -> i32 {
        self.beam.min(self.half + 1 - z.abs())
    }

    fn hull(&self) -> Layout {
        let mut layout = Layout::new();
        for z in -self.half..=self.half {
            let width = self.width(z);
            for x in -width..=width {
                let ballast = x.abs() <= 1 && z.abs() <= self.ballast;
                layout.insert([x, 0, z], if ballast { BALLAST } else { PLANK });
                layout.insert([x, 3, z], PLANK);

                // 渐窄的艏艉也要封边，空舱才不会从相邻船段漏水。
                let edge = x.abs() == width
                    || x.abs() > self.width(z - 1)
                    || x.abs() > self.width(z + 1)
                    || z.abs() == self.half;
                if edge {
                    let band = x.abs() == self.beam && z.abs() <= self.half - self.beam;
                    let (lower, upper) = match (band, self.skill) {
                        (true, Skill::Recruit) if z >= 1 => (PLANK, RIVETED),
                        (true, Skill::Recruit) => (PLANK, PLANK),
                        (true, Skill::Regular) => (RIVETED, RIVETED),
                        (true, Skill::Veteran) => (WELDED, WELDED),
                        (false, _) => (PLANK, PLANK),
                    };
                    layout.insert([x, 1, z], lower);
                    layout.insert([x, 2, z], upper);
                }
            }
        }
        layout
    }
}

fn turret(layout: &mut Layout, z: i32, [dx, dz]: [i32; 2], heavy: bool) {
    layout.insert([0, 3, z], LOADER);
    let (ring, count) = if heavy {
        (HEAVY_RING, 4)
    } else {
        (LIGHT_RING, 2)
    };
    layout.insert([0, 4, z], ring);
    layout.insert([0, 5, z], PLANK);
    for i in 1..=count {
        layout.insert([dx * i, 5, z + dz * i], BARREL);
    }
}
