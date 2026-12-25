//! 自定义玩法包测试件：一种生物、一个方块、一个物品，两边各装一份，服务端记下每次回调。

use mw_items::{Catalog, DataError};
use mw_net_glue::CustomPacks;
use mw_network::authority::{
    ActorKind, Handled, PackManifest, PackWorld, ServerPack, ServerPacks, ENGINE_VERSION,
};
use mw_play::{ActorSpec, ActorTypeReg, GameplayPack, Residency};
use mw_world::{BlockDef, BlockPos, ChunkPos, Coord, Registry, CHUNK_SIZE};
use std::sync::{Arc, Mutex};

pub(super) const BLOCK: &str = "probe:block";
pub(super) const GEM: &str = "probe:gem";
/// 物品和方块同名的一对：物品 `probe_brick` 放下是方块 `base:probe_brick`。
pub(super) const BRICK: &str = "probe_brick";
pub(super) const BRICK_BLOCK: &str = "base:probe_brick";
/// 带命名空间的成对物品和方块：物品 `probe:lamp` 放下是方块 `probe:lamp`。
pub(super) const LAMP: &str = "probe:lamp";
pub(super) const CRITTER: &str = "base:probe_critter";

#[derive(Default)]
pub(super) struct Seen {
    pub used: Vec<(BlockPos, u8)>,
    /// 右键到别的方块时记下格子；一律不接。
    pub passed: Vec<BlockPos>,
    pub broken: Vec<BlockPos>,
    pub attacked: Vec<u64>,
    pub handled: Vec<u64>,
    pub steps: u64,
    /// 下一步把这只生物沿 x 移 16 米。
    pub shift: Option<u64>,
    /// 移动那一步里按新区块查到的生物。
    pub moved: Vec<u64>,
}

struct Server(Arc<Mutex<Seen>>);
struct Client;

fn manifest() -> PackManifest {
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

fn spec() -> ActorSpec {
    ActorSpec {
        half_width_mm: 300,
        height_mm: 900,
        speed_mm_s: 0,
        residency: Residency::Persistent,
    }
}

fn blocks(registry: &mut Registry) -> Result<(), String> {
    registry.register(BlockDef::solid(BLOCK, 1))?;
    registry.register(BlockDef::solid(BRICK_BLOCK, 1))?;
    registry.register(BlockDef::solid(LAMP, 1))?;
    Ok(())
}

fn items(catalog: &mut Catalog) -> Result<(), DataError> {
    catalog.append(
        r#"{"items":[{"key":"probe_brick","name":"试砖","category":"material","max_stack":64},{"key":"probe:lamp","name":"试灯","category":"material","max_stack":64},{"key":"probe:gem","name":"试件","category":"material","max_stack":64}]}"#,
        r#"{"recipes":[]}"#,
    )
}

impl GameplayPack for Client {
    fn id(&self) -> &'static str {
        "probe"
    }

    fn manifest(&self) -> Option<PackManifest> {
        Some(manifest())
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        blocks(registry)
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        items(catalog)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        vec![ActorTypeReg {
            kind: CRITTER,
            spec: spec(),
            tile_block: "base:stone",
        }]
    }
}

impl ServerPack for Server {
    fn manifest(&self) -> PackManifest {
        manifest()
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        blocks(registry)
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        items(catalog)
    }

    fn actor_kinds(&self) -> Vec<ActorKind> {
        vec![ActorKind {
            kind: CRITTER,
            spec: spec(),
        }]
    }

    fn on_attack_actor(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        actor: u64,
    ) -> Result<Handled, String> {
        self.0.lock().unwrap().attacked.push(actor);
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

    fn on_use_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        face: u8,
    ) -> Result<Handled, String> {
        if world.block(at).as_deref() != Some(BLOCK) {
            self.0.lock().unwrap().passed.push(at);
            return Ok(Handled::Ignored);
        }
        self.0.lock().unwrap().used.push((at, face));
        Ok(Handled::Consumed)
    }

    fn on_break_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        block: &str,
    ) -> Result<Handled, String> {
        if block != BLOCK {
            return Ok(Handled::Ignored);
        }
        world.drop_item(GEM, 1)?;
        self.0.lock().unwrap().broken.push(at);
        Ok(Handled::Consumed)
    }

    fn step(&mut self, world: &mut dyn PackWorld, _now_ms: u64) -> Result<(), String> {
        let mut seen = self.0.lock().unwrap();
        seen.steps += 1;
        let Some(mut actor) = seen.shift.and_then(|id| world.actor(id)) else {
            return Ok(());
        };
        actor.pose.pos_mm[0] += 16_000;
        world.set_actor_pose(actor.id, actor.pose)?;
        let size = CHUNK_SIZE as Coord * 1_000;
        let [x, y, z] = actor.pose.pos_mm.map(|v| v.div_euclid(size));
        let there = world.actors_in_chunk(ChunkPos::new(x, y, z));
        seen.moved = there.iter().map(|a| a.id).collect();
        seen.shift = None;
        Ok(())
    }
}

pub(super) fn packs() -> (CustomPacks, Arc<Mutex<Seen>>) {
    let seen = Arc::new(Mutex::new(Seen::default()));
    let packs = CustomPacks {
        server: ServerPacks::new(vec![Box::new(Server(seen.clone()))]),
        client: vec![Box::new(Client)],
    };
    (packs, seen)
}
