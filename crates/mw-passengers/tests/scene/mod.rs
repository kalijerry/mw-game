//! 测试场景：一块会动的平板，下面可以有主世界的地面。
#![allow(dead_code)]
use mw_motion::Pose;
use mw_passengers::{Build, Deck, Passengers, Place, Stage, Walker};
use mw_physics::{MaterialId, PhysicsRegistry};
use mw_player::{CellVec, Medium, VoxelView};
use mw_space::{Grid, Placed};
use mw_space_store::SpaceKey;

pub const DT: f64 = mw_physics::FIXED_DT;

/// 顶面在 y = 1 的一层地，`half` 是半边长。
pub struct Plate {
    pub half: i32,
    pub top: i32,
    pub material: String,
}

impl VoxelView for Plate {
    fn medium(&self, c: CellVec) -> Medium {
        let near = |v| (-self.half..=self.half).contains(&mw_coord::delta(v, 0));
        if mw_coord::delta(c.y, 0) == self.top && near(c.x) && near(c.z) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn material(&self, _: CellVec) -> MaterialId {
        MaterialId(self.material.clone())
    }
}

pub struct Scene {
    pub crew: Passengers,
    pub pose: Pose,
    pub plate: Plate,
    pub ground: Option<i32>,
    pub decks_gone: bool,
    pub materials: PhysicsRegistry,
    pub gravity: [f64; 3],
    pub steps: u32,
    done: u64,
}

pub fn place(pose: &Pose) -> Placed {
    Placed {
        grid: Grid::Straight,
        pose: *pose,
    }
}

pub fn walker(id: u64, at: [f64; 3], velocity: [f64; 3]) -> Walker {
    Walker {
        id,
        build: Build {
            radius: 0.35,
            height: 1.2,
        },
        speed_mm_s: 0,
        place: Place {
            at,
            velocity,
            yaw_mdeg: 0,
        },
    }
}

impl Scene {
    pub fn flat(half: i32, material: &str) -> Self {
        Self {
            crew: Passengers::new(7),
            pose: Pose::REST,
            plate: Plate {
                half,
                top: 0,
                material: material.into(),
            },
            ground: None,
            decks_gone: false,
            materials: PhysicsRegistry::with_defaults(),
            gravity: [0.0, -mw_physics::DEFAULT_BASE_GRAVITY, 0.0],
            steps: 1,
            done: 0,
        }
    }

    /// 甲板按加速度走一步。
    pub fn go(&mut self, accel: [f64; 3]) {
        let dt = DT * f64::from(self.steps);
        let pose = &mut self.pose;
        for ((at, v), by) in pose.at.iter_mut().zip(&mut pose.velocity).zip(accel) {
            *at += (*v + by * dt / 2.0) * dt;
            *v += by * dt;
        }
    }

    /// 名册走一步，结果写回 `who`；返回有没有报它的位置。
    pub fn step(&mut self, who: &mut Walker) -> bool {
        self.done += u64::from(self.steps);
        let world = Plate {
            half: 100_000,
            top: self.ground.unwrap_or(-100_000),
            material: "base:plain".into(),
        };
        let edge = f64::from(self.plate.half) + 3.0;
        let deck = Deck {
            key: SpaceKey(1),
            view: &self.plate,
            placed: place(&self.pose),
            reach: ([-edge, -2.0, -edge], [edge, 6.0, edge]),
            gravity: self.gravity,
        };
        let decks = if self.decks_gone { vec![] } else { vec![deck] };
        let stage = Stage {
            decks: &decks,
            world: &world,
            materials: &self.materials,
            gravity: self.gravity,
            now_ms: self.done * 25 / 3,
            steps: self.steps,
        };
        let moved = self.crew.step(&stage, &[*who]);
        if let Some(m) = moved.first() {
            who.place = m.place;
        }
        !moved.is_empty()
    }
}
