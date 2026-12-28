//! 测试用的船、地形和炮塔。
#![allow(dead_code)]

use mw_coord::Coord;
use mw_gunnery::*;
use std::collections::BTreeSet;

pub const LIGHT_AP: Round = Round {
    caliber: Caliber::Light,
    ammo: Ammo::Ap,
};

pub struct Ship {
    pub id: u64,
    pub at: [f64; 3],
    pub velocity: [f64; 3],
    pub cells: BTreeSet<[i32; 3]>,
}

impl Ship {
    pub fn new(id: u64, at: [f64; 3]) -> Self {
        Self {
            id,
            at,
            velocity: [0.0; 3],
            cells: BTreeSet::new(),
        }
    }

    /// 在 `x` 处竖一堵一格厚的墙。
    pub fn wall(mut self, x: i32) -> Self {
        for y in -20..20 {
            for z in -5..6 {
                self.cells.insert([x, y, z]);
            }
        }
        self
    }

    pub fn with_parts(mut self, parts: &[Part]) -> Self {
        self.cells.extend(parts.iter().map(|p| p.cell));
        self
    }
}

impl Hull for Ship {
    fn id(&self) -> HullId {
        HullId(self.id)
    }

    fn pose(&self, step: u64) -> Pose {
        let t = step as f64 / f64::from(STEP_HZ);
        Pose {
            at: [0, 1, 2].map(|a| self.at[a] + self.velocity[a] * t),
            velocity: self.velocity,
            ..Pose::REST
        }
    }

    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        let mut lo = [i32::MAX; 3];
        let mut hi = [i32::MIN; 3];
        for c in &self.cells {
            for a in 0..3 {
                lo[a] = lo[a].min(c[a]);
                hi[a] = hi[a].max(c[a] + 1);
            }
        }
        (lo, hi)
    }

    fn solid(&self, cell: [i32; 3]) -> bool {
        self.cells.contains(&cell)
    }
}

/// `level` 以下是水。
pub struct Sea {
    pub level: Coord,
}

impl Terrain for Sea {
    fn medium(&self, cell: [Coord; 3]) -> Medium {
        if cell[1] < self.level {
            Medium::Water
        } else {
            Medium::Air
        }
    }
}

/// 朝 `+x`、座圈在原点上方一格的炮塔部件。
pub fn parts(caliber: Caliber, barrel: i32) -> Vec<Part> {
    let part = |kind, cell| Part {
        kind,
        caliber,
        cell,
    };
    let mut out = vec![
        part(PartKind::Ring, [0, 1, 0]),
        part(PartKind::Loader, [0, 0, 0]),
    ];
    out.extend((1..=barrel).map(|k| part(PartKind::Barrel, [k, 2, 0])));
    out
}

pub const TURRET: TurretId = TurretId(1);

/// 一艘带轻炮的船和装填好一发的总账。
pub fn armed(at: [f64; 3]) -> (Ship, Gunnery) {
    let parts = parts(Caliber::Light, 3);
    let ship = Ship::new(1, at).with_parts(&parts);
    let mut guns = Gunnery::new();
    let mount = Mount::assemble(&parts).unwrap();
    guns.add_turret(TURRET, ship.id(), mount).unwrap();
    guns.supply(ship.id(), LIGHT_AP, 5);
    guns.load(TURRET, Ammo::Ap).unwrap();
    guns.advance_to(4000, &Sea { level: -1000 }, &[&ship]);
    (ship, guns)
}
