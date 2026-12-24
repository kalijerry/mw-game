//! 测试包：一种生物、一个方块、一个物品，记下每次回调。

use mw_items::{Catalog, DataError};
use mw_network::authority::{
    ActorKind, Handled, PackManifest, PackWorld, ServerPack, ServerPacks, ENGINE_VERSION,
};
use mw_runtime::{ActorSpec, Residency};
use mw_world::{BlockDef, BlockPos, ChunkPos, Registry};
use std::sync::{Arc, Mutex};

pub const BLOCK: &str = "probe:block";
pub const GEM: &str = "probe:gem";
pub const CRITTER: &str = "base:probe_critter";

#[derive(Default)]
pub struct Seen {
    pub used: Vec<(BlockPos, u8, Option<String>)>,
    pub broken: Vec<(BlockPos, String)>,
    pub attacked: Vec<u64>,
    pub handled: Vec<u64>,
    pub reject: bool,
    /// 下一步把这只生物沿 x 移 16 米。
    pub shift: Option<u64>,
    /// 设了就让固定步长记下改动后报错。
    pub fail_step: bool,
    pub steps: u64,
    /// 最近一步在区块 (1, 0, 0) 里查到的生物。
    pub east: Vec<u64>,
}

pub struct Probe(Arc<Mutex<Seen>>);

impl ServerPack for Probe {
    fn manifest(&self) -> PackManifest {
        PackManifest {
            id: "probe",
            version: ENGINE_VERSION,
            engine_min: ENGINE_VERSION,
            deps: &[],
            conflicts: &[],
            namespaces: &[],
            domains: &[],
        }
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registry.register(BlockDef::solid(BLOCK, 1))?;
        Ok(())
    }

    fn actor_kinds(&self) -> Vec<ActorKind> {
        let spec = ActorSpec {
            half_width_mm: 300,
            height_mm: 900,
            speed_mm_s: 0,
            residency: Residency::Persistent,
        };
        vec![ActorKind {
            kind: CRITTER,
            spec,
        }]
    }

    fn on_attack_actor(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        actor: u64,
    ) -> Result<Handled, String> {
        let mut seen = self.0.lock().unwrap();
        seen.attacked.push(actor);
        world.drop_item(GEM, 1)?;
        if seen.reject {
            return Err("probe says no".into());
        }
        Ok(Handled::Consumed)
    }

    fn on_use_actor(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        actor: u64,
    ) -> Result<Handled, String> {
        self.0.lock().unwrap().handled.push(actor);
        Ok(Handled::Consumed)
    }

    fn step(&mut self, world: &mut dyn PackWorld, _now_ms: u64) -> Result<(), String> {
        let mut seen = self.0.lock().unwrap();
        seen.steps += 1;
        if let Some(mut actor) = seen.shift.and_then(|id| world.actor(id)) {
            actor.pose.pos_mm[0] += 16_000;
            world.set_actor_pose(actor.id, actor.pose)?;
            if seen.fail_step {
                world.drop_item_at(BlockPos::new(1, 1, 0), GEM, 1)?;
                return Err("probe step fails".into());
            }
            seen.shift = None;
        }
        let east = world.actors_in_chunk(ChunkPos::new(1, 0, 0));
        seen.east = east.iter().map(|a| a.id).collect();
        Ok(())
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(
            r#"{"items":[{"key":"probe:gem","name":"试件","category":"material","max_stack":64}]}"#,
            r#"{"recipes":[]}"#,
        )
    }

    fn on_use_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        face: u8,
    ) -> Result<Handled, String> {
        let mut seen = self.0.lock().unwrap();
        seen.used.push((at, face, world.block(at)));
        world.drop_item(GEM, 2)?;
        world.tell("probe used");
        if seen.reject {
            return Err("probe says no".into());
        }
        Ok(Handled::Consumed)
    }

    fn on_break_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        block: &str,
    ) -> Result<Handled, String> {
        let mut seen = self.0.lock().unwrap();
        seen.broken.push((at, block.to_owned()));
        world.drop_item(GEM, 1)?;
        if seen.reject {
            return Err("probe says no".into());
        }
        Ok(Handled::Consumed)
    }
}

pub fn probe() -> (ServerPacks, Arc<Mutex<Seen>>) {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let pack = Probe(seen.clone());
    (ServerPacks::new(vec![Box::new(pack)]), seen)
}
