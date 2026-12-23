//! 一个维度里的全部区域：给每辆载具挑一片，再把每件事转给它所在的那片。
mod env;
mod moves;

pub(crate) use env::RegionEnv;
use env::SharedMedium;

use crate::catalog::Catalog;
use crate::region::{Region, REACH};
use mw_motion::Pose;
use mw_physics::{
    DimensionId, FrameSample, GravitySample, MediumField, MediumSample, PhysicsError,
    UniformGravity,
};
use mw_vehicle::{
    Cell, Cell3, Controls, CraftId, DeckContactReport, Event, Grid, Memory, OriginAndCenter,
    Refuse, RingDeck, Status, Tune, Wheel,
};
use mw_world::{BlockAccess, BlockPos};
use std::collections::BTreeMap;

/// 新来的离原点这么近才进已有的区域，留出余量，免得刚进去就要换。
const HOME: f64 = REACH * 0.75;

/// 哪片区域里的哪一辆。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Body {
    pub region: u32,
    pub craft: CraftId,
}

/// 全部区域。0 号的原点就是世界原点，一直都在；别的空了就收掉。
pub(crate) struct Regions {
    /// 物理参数，每步之前交给各区域。
    pub tune: Tune,
    dt: f32,
    env: RegionEnv,
    time_ms: u64,
    decks: Vec<RingDeck>,
    next: u32,
    all: BTreeMap<u32, Region>,
}

impl Regions {
    pub fn new(dt: f32, tune: Tune) -> Self {
        let env = RegionEnv::default();
        let mut home = Region::new(dt, tune);
        env.apply(&mut home);
        Self {
            tune,
            dt,
            env,
            time_ms: 0,
            decks: Vec::new(),
            next: 1,
            all: BTreeMap::from([(0, home)]),
        }
    }

    pub fn env(&self) -> RegionEnv {
        self.env.clone()
    }

    pub fn of(&self, b: Body) -> Option<&Region> {
        self.all.get(&b.region)
    }

    fn of_mut(&mut self, b: Body) -> Option<&mut Region> {
        self.all.get_mut(&b.region)
    }

    fn open(&mut self, at: [f64; 3]) -> u32 {
        let mut region = Region::new(self.dt, self.tune).around(at);
        self.env.apply(&mut region);
        region.physics.set_time_ms(self.time_ms);
        region.set_ring_decks(&self.decks);
        let id = self.next;
        self.next += 1;
        self.all.insert(id, region);
        id
    }

    fn housing(&self, at: &[[f64; 3]]) -> Option<u32> {
        let fits = |r: &Region| at.iter().all(|at| r.away(*at) < HOME);
        self.all.iter().find(|(_, r)| fits(r)).map(|(id, _)| *id)
    }

    pub fn add(&mut self, grid: Grid, pose: &Pose, loose: bool) -> Result<Body, Refuse> {
        if !pose.at.iter().all(|v| v.is_finite()) {
            return Err(Refuse::BadPose);
        }
        let region = self
            .housing(&[pose.at])
            .unwrap_or_else(|| self.open(pose.at));
        self.add_to(region, grid, pose, loose)
    }

    fn add_to(
        &mut self,
        region: u32,
        grid: Grid,
        pose: &Pose,
        loose: bool,
    ) -> Result<Body, Refuse> {
        let home = self.all.get_mut(&region).ok_or(Refuse::BadPose)?;
        let craft = home.add(grid, pose, loose)?;
        Ok(Body { region, craft })
    }

    /// 走一步，返回每片区域里发生的事。
    pub fn step<W: BlockAccess + ?Sized>(
        &mut self,
        world: &W,
        catalog: &Catalog,
        time_ms: u64,
    ) -> Vec<(u32, Vec<Event>)> {
        self.time_ms = time_ms;
        let mut out = Vec::new();
        for (id, region) in &mut self.all {
            region.physics.tune = self.tune;
            region.physics.set_time_ms(time_ms);
            let events = region.step(world, catalog);
            if !events.is_empty() {
                out.push((*id, events));
            }
        }
        out
    }

    /// 某片区域里的一格换成世界的一格。
    pub fn block(&self, region: u32, at: Cell3) -> Option<BlockPos> {
        self.all.get(&region)?.block(at)
    }

    /// 某片区域里的一点换成世界坐标。
    pub fn outward(&self, region: u32, at: [f32; 3]) -> [f64; 3] {
        let at = at.map(f64::from);
        self.all.get(&region).map_or(at, |r| r.outward(at))
    }

    pub fn ground_changed(&mut self, at: BlockPos) {
        for r in self.all.values_mut() {
            r.ground_changed(at);
        }
    }

    pub fn set_gravity_field(&mut self, field: UniformGravity) {
        self.env.gravity = Some(field);
        for r in self.all.values_mut() {
            r.physics.set_gravity_field(field);
        }
    }

    pub fn set_medium_field<F>(&mut self, field: F)
    where
        F: MediumField + Send + Sync + 'static,
    {
        let shared = SharedMedium::new(field);
        self.env.medium = Some(shared.clone());
        for r in self.all.values_mut() {
            r.physics.set_medium_field(shared.clone());
        }
    }

    pub fn clear_medium_field(&mut self) {
        self.env.medium = None;
        for r in self.all.values_mut() {
            r.physics.clear_medium_field();
        }
    }

    pub fn medium_sample(&self, at: [f64; 3], time_ms: u64) -> MediumSample {
        self.all[&0].physics.medium_sample(at, time_ms)
    }

    pub fn set_dimension(&mut self, dim: DimensionId) {
        self.env.dimension = Some(dim.clone());
        for r in self.all.values_mut() {
            r.physics.set_dimension(dim.clone());
        }
    }

    pub fn hold_flood_volumes(&self, b: Body) -> Vec<f32> {
        self.of(b)
            .map_or_else(Vec::new, |r| r.physics.hold_flood_volumes(b.craft))
    }

    pub fn set_gravity_sample(&mut self, sample: GravitySample) -> Result<(), PhysicsError> {
        self.set_gravity_field(UniformGravity::with_accel(sample.accel)?);
        self.time_ms = sample.time_ms;
        for r in self.all.values_mut() {
            r.physics.set_time_ms(sample.time_ms);
        }
        Ok(())
    }

    /// 重力到处一样，问哪片区域都行。
    pub fn gravity_sample(&self, at: [f64; 3], time_ms: u64) -> GravitySample {
        self.all[&0].physics.gravity_sample(at, time_ms)
    }

    pub fn set_ring_decks(&mut self, decks: Vec<RingDeck>) {
        self.decks = decks;
        for r in self.all.values_mut() {
            r.set_ring_decks(&self.decks);
        }
    }

    pub fn last_deck_contacts(&self) -> Vec<DeckContactReport> {
        let each = |r: &Region| {
            let found = r.physics.last_deck_contacts().iter();
            let out = found.map(|c| DeckContactReport {
                point: r.outward(c.point),
                ..*c
            });
            out.collect::<Vec<_>>()
        };
        self.all.values().flat_map(each).collect()
    }

    pub fn frame_sample(&self, b: Body) -> Option<FrameSample> {
        let r = self.of(b)?;
        let s = r.physics.frame_sample(b.craft)?;
        Some(FrameSample {
            origin: r.outward(s.origin),
            ..s
        })
    }

    pub fn origin_and_center(&self, b: Body) -> Option<OriginAndCenter> {
        self.of(b)?.origin_and_center(b.craft)
    }

    pub fn reset_motion_anchor(&mut self, b: Body) {
        if let Some(r) = self.of_mut(b) {
            r.physics.reset_motion_anchor(b.craft);
        }
    }

    pub fn pose(&self, b: Body) -> Option<Pose> {
        self.of(b)?.pose(b.craft)
    }

    pub fn status(&self, b: Body) -> Option<Status> {
        self.of(b)?.physics.status(b.craft)
    }

    pub fn armor_state(&self, b: Body) -> Option<&mw_armor::ArmorState> {
        self.of(b)?.physics.armor_state(b.craft)
    }

    pub fn grid(&self, b: Body) -> Option<&Grid> {
        self.of(b)?.physics.grid(b.craft)
    }

    pub fn wheels(&self, b: Body) -> &[Wheel] {
        self.of(b).map_or(&[], |r| r.physics.wheels(b.craft))
    }

    pub fn motors(&self, b: Body) -> (&[Cell3], f32) {
        self.of(b).map_or((&[], 0.0), |r| r.physics.motors(b.craft))
    }

    pub fn current(&self, b: Body) -> f32 {
        self.of(b).map_or(0.0, |r| r.physics.current(b.craft))
    }

    pub fn energize(&mut self, b: Body, current: f32) {
        if let Some(r) = self.of_mut(b) {
            r.physics.energize(b.craft, current);
        }
    }

    pub fn memory(&self, b: Body) -> Option<Memory> {
        self.of(b)?.physics.memory(b.craft)
    }

    pub fn recall(&mut self, b: Body, memory: &Memory) {
        if let Some(r) = self.of_mut(b) {
            r.physics.recall(b.craft, memory);
        }
    }

    pub fn control(&mut self, b: Body, controls: Controls) {
        if let Some(r) = self.of_mut(b) {
            r.physics.control(b.craft, controls);
        }
    }

    pub fn remove(&mut self, b: Body) -> Option<Grid> {
        self.of_mut(b)?.physics.remove(b.craft)
    }

    pub fn edit(&mut self, b: Body, at: Cell3, cell: Option<Cell>) -> Result<Vec<Event>, Refuse> {
        let r = self.of_mut(b).ok_or(Refuse::Missing)?;
        r.physics.edit(b.craft, at, cell)
    }
}
