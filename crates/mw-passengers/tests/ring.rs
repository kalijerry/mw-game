//! 旋转空间站：里圈靠离心力站住，停转就失重，外圈站不住。
mod scene;

use mw_motion::{Pose, Quat};
use mw_passengers::{Deck, Passengers, Stage, Walker};
use mw_physics::PhysicsRegistry;
use mw_player::{Bend, CellVec, Medium, VoxelView};
use mw_ring::{Cell, RingShape, Zone};
use mw_space::{Grid, Mover, Placed};
use mw_space_store::SpaceKey;

/// 光秃秃的环：表皮以下实心，没有别的方块。
struct Hull(RingShape);

impl VoxelView for Hull {
    fn medium(&self, c: CellVec) -> Medium {
        let cell = Cell {
            u: mw_coord::delta(c.x, 0),
            h: mw_coord::delta(c.y, 0),
            s: mw_coord::delta(c.z, 0),
        };
        if cell.h < 0 || self.0.is_frame(cell) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn bend(&self) -> Option<&dyn Bend> {
        None
    }
}

struct Void;

impl VoxelView for Void {
    fn medium(&self, _: CellVec) -> Medium {
        Medium::Air
    }
}

struct Station {
    shape: RingShape,
    crew: Passengers,
    angle: f64,
    omega: f64,
    done: u64,
}

impl Station {
    /// 里圈甲板半径约 50 格。
    fn new(omega: f64) -> Self {
        let shape = (200..480)
            .filter_map(|along| RingShape::for_dimensions(along, 80))
            .min_by(|a, b| {
                let off = |r: &RingShape| (r.inner_deck_radius() - 50.0).abs();
                off(a).total_cmp(&off(b))
            })
            .unwrap();
        assert!((shape.inner_deck_radius() - 50.0).abs() < 0.2);
        Self {
            shape,
            crew: Passengers::new(1),
            angle: 0.0,
            omega,
            done: 0,
        }
    }

    fn placed(&self) -> Placed {
        Placed {
            grid: Grid::Ring(self.shape),
            pose: Pose {
                turn: Quat::about([0.0, 0.0, 1.0], self.angle),
                spin: [0.0, 0.0, self.omega],
                ..Pose::REST
            },
        }
    }

    fn middle_of(&self, zone: Zone) -> f64 {
        let all: Vec<f64> = (0..80)
            .map(|s| f64::from(s) + 0.5)
            .filter(|&s| self.shape.zone(s) == zone)
            .collect();
        all[all.len() / 2]
    }

    fn standing(&self, zone: Zone) -> Walker {
        let spot = self.placed().leave(Mover {
            at: [10.5, 0.01, self.middle_of(zone)],
            velocity: [0.0; 3],
        });
        scene::walker(1, spot.at, spot.velocity)
    }

    fn step(&mut self, who: &mut Walker) {
        self.done += 1;
        self.angle += self.omega * scene::DT;
        let hull = Hull(self.shape);
        let far = f64::INFINITY;
        let deck = Deck {
            key: SpaceKey(4),
            view: &hull,
            placed: self.placed(),
            reach: ([-far, -1.0, -far], [far, self.shape.field_leave(), far]),
            gravity: [0.0; 3],
        };
        let materials = PhysicsRegistry::with_defaults();
        let stage = Stage {
            decks: &[deck],
            world: &Void,
            materials: &materials,
            gravity: [0.0; 3],
            now_ms: self.done * 25 / 3,
            steps: 1,
        };
        if let Some(m) = self.crew.step(&stage, &[*who]).first() {
            who.place = m.place;
        }
    }
}

#[test]
fn the_inner_wall_holds_by_spin_and_lets_go_when_it_stops() {
    let mut s = Station::new(0.2);
    let mut who = s.standing(Zone::Inner);
    s.step(&mut who);
    let (_, from, _) = s.crew.aboard(1).unwrap();
    for _ in 0..600 {
        s.step(&mut who);
    }
    let load = s.crew.load(1).unwrap();
    assert!((load - 2.0).abs() < 0.05, "支持力 {load}");
    let (_, at, _) = s.crew.aboard(1).unwrap();
    assert!((at[0] - from[0]).abs() < 0.01, "站着不该被甩着跑：{at:?}");

    // 停转以后，剩下的支持力只来自它自己还在沿内壁滑，越滑越慢，支持力跟着没了。
    while s.omega > 0.0 {
        s.omega = (s.omega - 0.02 * scene::DT).max(0.0);
        s.step(&mut who);
    }
    let mut before = s.crew.load(1).unwrap();
    for _ in 0..5 {
        for _ in 0..600 {
            s.step(&mut who);
        }
        let v = who.place.velocity;
        let load = s.crew.load(1).unwrap();
        let own = (v[0] * v[0] + v[1] * v[1]) / s.shape.inner_deck_radius();
        assert!(load < before && (load - own).abs() < 0.01, "{load} {own}");
        before = load;
    }
    assert!(before < 0.06, "{before}");
}

#[test]
fn standing_still_in_a_dead_station_weighs_nothing() {
    let mut s = Station::new(0.0);
    let mut who = s.standing(Zone::Inner);
    let from = who.place.at;
    for _ in 0..600 {
        s.step(&mut who);
        assert!(s.crew.load(1).is_none_or(|n| n < 1e-6));
    }
    let still = |(a, b): (&f64, &f64)| (a - b).abs() < 0.02;
    assert!(who.place.at.iter().zip(&from).all(still), "{:?}", who.place);
}

#[test]
fn a_dead_station_does_not_pull_anyone_down() {
    let mut s = Station::new(0.0);
    let mut who = s.standing(Zone::Inner);
    // 离地半格，静止。没有转动就没有任何东西拉它。
    let up = [-who.place.at[0], -who.place.at[1], 0.0];
    let len = up[0].hypot(up[1]);
    for (at, up) in who.place.at.iter_mut().zip(&up[..2]) {
        *at += up / len * 0.5;
    }
    let from = who.place.at;
    for _ in 0..1_200 {
        s.step(&mut who);
    }
    let still = |(a, b): (&f64, &f64)| (a - b).abs() < 0.01;
    assert!(who.place.at.iter().zip(&from).all(still), "{:?}", who.place);
}

#[test]
fn the_outer_wall_throws_it_off() {
    let mut s = Station::new(0.2);
    let mut who = s.standing(Zone::Outer);
    let far = |w: &Walker| w.place.at[0].hypot(w.place.at[1]);
    let from = far(&who);
    let speed = who.place.velocity;
    for _ in 0..600 {
        s.step(&mut who);
    }
    // 五秒里沿切线飞出去，速度大小不变。
    let v = |v: [f64; 3]| v[0].hypot(v[1]);
    assert!(far(&who) > from + 5.0, "{} {}", from, far(&who));
    assert!((v(who.place.velocity) - v(speed)).abs() < 0.05);
}
