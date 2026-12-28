//! 测试用的海面、船和简单的航行模型。
#![allow(dead_code)]

use mw_coord::Coord;
use mw_enemy_ship::*;
use mw_gunnery::*;
use mw_motion::Quat;
use std::collections::{BTreeMap, BTreeSet};

pub const GUNS: u64 = 4;

pub struct Sea;

impl Terrain for Sea {
    fn medium(&self, cell: [Coord; 3]) -> Medium {
        if cell[1] < 0 {
            Medium::Water
        } else {
            Medium::Air
        }
    }
}

/// 一艘船：船首朝 `-z`，`heading` 是船首方位角（度，`+x` 向 `+z`）。
#[derive(Clone)]
pub struct Ship {
    pub id: u64,
    pub at: [f64; 3],
    pub heading: f64,
    pub speed: f64,
    cells: BTreeSet<[i32; 3]>,
    bounds: ([i32; 3], [i32; 3]),
}

impl Ship {
    /// 宽 9、高 6、长 101 的船壳。
    pub fn new(id: u64, at: [f64; 3], heading: f64) -> Self {
        let mut ship = Self {
            id,
            at,
            heading,
            speed: 0.0,
            cells: BTreeSet::new(),
            bounds: ([i32::MAX; 3], [i32::MIN; 3]),
        };
        for x in -4..=4 {
            for y in -2..4 {
                for z in -50..=50 {
                    ship.add([x, y, z]);
                }
            }
        }
        ship
    }

    // 只在组装时更新包围盒，避免每发弹每个物理步重扫船壳。
    fn add(&mut self, cell: [i32; 3]) {
        self.cells.insert(cell);
        for (axis, value) in cell.into_iter().enumerate() {
            self.bounds.0[axis] = self.bounds.0[axis].min(value);
            self.bounds.1[axis] = self.bounds.1[axis].max(value + 1);
        }
    }

    fn pose_now(&self) -> Pose {
        let (sin, cos) = self.heading.to_radians().sin_cos();
        Pose {
            at: self.at,
            turn: Quat::about([0.0, 1.0, 0.0], (-90.0 - self.heading).to_radians()),
            velocity: [cos * self.speed, 0.0, sin * self.speed],
            spin: [0.0; 3],
        }
    }

    /// 按车钟和舵走 `dt` 秒。
    pub fn sail(&mut self, telegraph: Telegraph, rudder: f32, dt: f64) {
        let goal = f64::from(telegraph.throttle()) * 9.0;
        self.speed += (goal - self.speed).clamp(-0.5 * dt, 0.5 * dt);
        self.heading += f64::from(rudder) * 6.0 * (self.speed.abs() / 9.0) * dt;
        let v = self.pose_now().velocity;
        self.at = [0, 1, 2].map(|a| self.at[a] + v[a] * dt);
    }

    pub fn contact(&self) -> Contact {
        Contact {
            pose: self.pose_now(),
            bounds: self.bounds(),
        }
    }
}

impl Hull for Ship {
    fn id(&self) -> HullId {
        HullId(self.id)
    }

    fn pose(&self, _step: u64) -> Pose {
        self.pose_now()
    }

    fn bounds(&self) -> ([i32; 3], [i32; 3]) {
        self.bounds
    }

    fn solid(&self, cell: [i32; 3]) -> bool {
        self.cells.contains(&cell)
    }
}

/// 一场一对一：敌舰自己开，对手按给定的车钟直航。
pub struct Battle {
    pub enemy: Ship,
    pub player: Ship,
    pub player_order: (Telegraph, f32),
    pub captain: Captain,
    pub condition: Condition,
    pub guns: Gunnery,
    pub now_ms: u64,
    pub orders: Orders,
    pub shots: u32,
    pub hits: u32,
    mine: BTreeMap<ShellId, ()>,
    falls: Vec<Fall>,
    visible: bool,
}

impl Battle {
    pub fn new(captain: Captain, mut enemy: Ship, player: Ship) -> Self {
        let mut guns = Gunnery::new();
        // 前后各两座，朝左右两舷。
        let layout = [
            (Facing::PosX, -30),
            (Facing::NegX, -10),
            (Facing::PosX, 10),
            (Facing::NegX, 30),
        ];
        for (n, (facing, z)) in layout.into_iter().enumerate() {
            let dx = if facing == Facing::PosX { 1 } else { -1 };
            let part = |kind, cell| Part {
                kind,
                caliber: Caliber::Heavy,
                cell,
            };
            let mut parts = vec![
                part(PartKind::Ring, [0, 5, z]),
                part(PartKind::Loader, [0, 4, z]),
            ];
            parts.extend((1..=6).map(|k| part(PartKind::Barrel, [dx * k, 6, z])));
            for part in &parts {
                enemy.add(part.cell);
            }
            let mount = Mount::assemble(&parts).unwrap();
            assert_eq!(mount.facing(), facing);
            guns.add_turret(TurretId(n as u64), enemy.id(), mount)
                .unwrap();
        }
        for ammo in [Ammo::Ap, Ammo::He] {
            let caliber = Caliber::Heavy;
            guns.supply(enemy.id(), Round { caliber, ammo }, 500);
        }
        Self {
            enemy,
            player,
            player_order: (Telegraph::Stop, 0.0),
            captain,
            condition: Condition::default(),
            guns,
            now_ms: 0,
            orders: Orders::default(),
            shots: 0,
            hits: 0,
            mine: BTreeMap::new(),
            falls: Vec::new(),
            visible: true,
        }
    }

    pub fn gun_views(&self) -> Vec<Gun> {
        let stock = |ammo| {
            let caliber = Caliber::Heavy;
            self.guns.stock(self.enemy.id(), Round { caliber, ammo })
        };
        (0..GUNS)
            .filter_map(|n| {
                let id = TurretId(n);
                self.guns.turret(id).map(|turret| Gun {
                    id,
                    turret: *turret,
                    ap: stock(Ammo::Ap),
                    he: stock(Ammo::He),
                })
            })
            .collect()
    }

    pub fn distance(&self) -> f64 {
        let d = [0, 2].map(|a| self.player.at[a] - self.enemy.at[a]);
        (d[0] * d[0] + d[1] * d[1]).sqrt()
    }

    /// 对手在敌舰船首右侧多少度。
    pub fn bearing(&self) -> f64 {
        let d = [0, 2].map(|a| self.player.at[a] - self.enemy.at[a]);
        let toward = d[1].atan2(d[0]).to_degrees();
        (toward - self.enemy.heading + 180.0).rem_euclid(360.0) - 180.0
    }

    /// 固定两船当前姿态，给舰长指定时刻的炮塔和落点。
    pub fn sight_at<'a>(&self, now_ms: u64, guns: &'a [Gun], falls: &'a [Fall]) -> Sight<'a> {
        Sight {
            now_ms,
            own: OwnShip {
                pose: self.enemy.pose_now(),
                condition: self.condition,
                guns,
            },
            target: self.visible.then(|| self.player.contact()),
            falls,
        }
    }

    /// 走一个决策周期。
    pub fn tick(&mut self) {
        let views = self.gun_views();
        let sight = self.sight_at(self.now_ms, &views, &self.falls);
        if let Some(orders) = self.captain.decide(&sight) {
            self.falls.clear();
            for (_, shell) in orders.man_guns(&mut self.guns, &self.enemy) {
                self.mine.insert(shell, ());
                self.shots += 1;
            }
            self.orders = orders;
        }
        let dt = DECIDE_MS as f64 / 1000.0;
        self.enemy
            .sail(self.orders.telegraph, self.orders.rudder, dt);
        self.player
            .sail(self.player_order.0, self.player_order.1, dt);
        self.now_ms += DECIDE_MS;
        let events = self
            .guns
            .advance_to(self.now_ms, &Sea, &[&self.enemy, &self.player]);
        for event in events {
            let (shell, at, hit) = match event {
                Event::Hit {
                    shell, at, hull, ..
                } => (shell, at, hull == self.player.id()),
                Event::Splash { shell, at, .. } => (shell, at, false),
                _ => continue,
            };
            if hit {
                self.hits += 1;
            }
            // 每发只报第一个落点。
            if self.mine.remove(&shell).is_some() {
                self.falls.push(Fall { at, hit });
            }
        }
    }

    pub fn run(&mut self, seconds: u64) {
        for _ in 0..seconds * 1000 / DECIDE_MS {
            self.tick();
        }
    }
}

pub fn captain(seed: u64, skill: Skill, style: Style) -> Captain {
    Captain::new(seed, Profile { skill, style })
}
