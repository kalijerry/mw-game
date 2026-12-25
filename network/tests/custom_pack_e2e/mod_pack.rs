//! 完全独立于内置玩法的示例模组 `lantern`：带事务性私有账本、单格方块、
//! 可放置命名空间物品、合成配方与自定义生物种类。

use mw_items::{Catalog, DataError};
use mw_network::authority::{
    ActorKind, Handled, PackManifest, PackTx, PackWorld, ServerPack, ServerPacks, ENGINE_VERSION,
};
use mw_runtime::{ActorSpec, Residency};
use mw_world::{BlockDef, BlockPos, Registry};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

pub const PACK_ID: &str = "lantern";
pub const SHRINE: &str = "lantern:shrine";
pub const TOKEN: &str = "lantern:token";
pub const RECIPE_ID: &str = "lantern:shrine";
pub const SPRITE: &str = "base:lantern_sprite";
/// 超过权威 `DROP_CAP = 512` 堆上限，用于诱发回调返回后宿主拒绝整次操作。
pub const OVERFLOW_COUNT: u32 = 513 * 64;

#[derive(Clone, Copy, Debug, Default)]
pub enum OverflowMode {
    #[default]
    None,
    UseBlock,
    BreakBlock,
    AttackActor,
    StepAt(BlockPos),
}

#[derive(Clone, Copy, Debug, Default)]
enum Pending {
    #[default]
    None,
    Use,
    Break,
    Attack,
    ActorUse,
    Step,
    IgnoredObs,
}

#[derive(Debug, Default)]
pub struct LedgerState {
    pub commits: u64,
    pub rollbacks: u64,
    pub uses: u64,
    pub breaks: u64,
    pub attacks: u64,
    pub actor_uses: u64,
    pub steps: u64,
    pub ignored_obs: u64,
    pub ignored_entered: u64,
    pub overflow: OverflowMode,
    pending: BTreeMap<PackTx, Pending>,
}

impl LedgerState {
    fn stage(&mut self, tx: Option<PackTx>, delta: Pending) {
        if let Some(tx) = tx {
            self.pending.insert(tx, delta);
        }
    }

    fn commit(&mut self, tx: PackTx) {
        self.commits += 1;
        match self.pending.remove(&tx).unwrap_or_default() {
            Pending::None => {}
            Pending::Use => self.uses += 1,
            Pending::Break => self.breaks += 1,
            Pending::Attack => self.attacks += 1,
            Pending::ActorUse => self.actor_uses += 1,
            Pending::Step => self.steps += 1,
            Pending::IgnoredObs => self.ignored_obs += 1,
        }
    }

    fn rollback(&mut self, tx: PackTx) {
        self.rollbacks += 1;
        self.pending.remove(&tx);
    }

    pub fn pending_len(&self) -> usize {
        self.pending.len()
    }
}

pub struct LanternPack {
    state: Arc<Mutex<LedgerState>>,
    active_tx: Option<PackTx>,
}

pub fn lantern_pack() -> (ServerPacks, Arc<Mutex<LedgerState>>) {
    let state = Arc::new(Mutex::new(LedgerState::default()));
    let pack = LanternPack {
        state: Arc::clone(&state),
        active_tx: None,
    };
    (ServerPacks::new(vec![Box::new(pack)]), state)
}

impl ServerPack for LanternPack {
    fn manifest(&self) -> PackManifest {
        PackManifest {
            id: PACK_ID,
            version: ENGINE_VERSION,
            engine_min: ENGINE_VERSION,
            deps: &[],
            conflicts: &[],
            namespaces: &["lantern"],
            domains: &[],
        }
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        registry.register(BlockDef::solid(SHRINE, 1))?;
        Ok(())
    }

    fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(
            r#"{"items":[
                {"key":"lantern:shrine","name":"灯祠","category":"material","max_stack":64},
                {"key":"lantern:token","name":"灯印","category":"material","max_stack":64}
            ]}"#,
            r#"{"recipes":[
                {"id":"lantern:shrine","output":{"item":"lantern:shrine","count":1},"shapeless":["cobble","cobble"]}
            ]}"#,
        )
    }

    fn actor_kinds(&self) -> Vec<ActorKind> {
        vec![ActorKind {
            kind: SPRITE,
            spec: ActorSpec {
                half_width_mm: 300,
                height_mm: 900,
                speed_mm_s: 0,
                residency: Residency::Persistent,
            },
        }]
    }

    fn begin(&mut self, tx: PackTx) {
        self.active_tx = Some(tx);
    }

    fn commit(&mut self, tx: PackTx) {
        if self.active_tx == Some(tx) {
            self.active_tx = None;
        }
        self.state.lock().unwrap().commit(tx);
    }

    fn rollback(&mut self, tx: PackTx) {
        if self.active_tx == Some(tx) {
            self.active_tx = None;
        }
        self.state.lock().unwrap().rollback(tx);
    }

    fn on_use_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        at: BlockPos,
        _face: u8,
    ) -> Result<Handled, String> {
        if world.block(at).as_deref() != Some(SHRINE) {
            let mut s = self.state.lock().unwrap();
            s.ignored_entered += 1;
            s.stage(self.active_tx, Pending::IgnoredObs);
            return Ok(Handled::Ignored);
        }
        let overflow = matches!(self.state.lock().unwrap().overflow, OverflowMode::UseBlock);
        self.state
            .lock()
            .unwrap()
            .stage(self.active_tx, Pending::Use);
        if overflow {
            world.drop_item(TOKEN, OVERFLOW_COUNT)?;
        }
        Ok(Handled::Consumed)
    }

    fn on_break_block(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        _at: BlockPos,
        block: &str,
    ) -> Result<Handled, String> {
        if block != SHRINE {
            return Ok(Handled::Ignored);
        }
        let overflow = matches!(
            self.state.lock().unwrap().overflow,
            OverflowMode::BreakBlock
        );
        self.state
            .lock()
            .unwrap()
            .stage(self.active_tx, Pending::Break);
        if overflow {
            world.drop_item(TOKEN, OVERFLOW_COUNT)?;
        } else {
            world.drop_item(TOKEN, 1)?;
        }
        Ok(Handled::Consumed)
    }

    fn on_attack_actor(
        &mut self,
        world: &mut dyn PackWorld,
        _player: u64,
        _actor: u64,
    ) -> Result<Handled, String> {
        let overflow = matches!(
            self.state.lock().unwrap().overflow,
            OverflowMode::AttackActor
        );
        self.state
            .lock()
            .unwrap()
            .stage(self.active_tx, Pending::Attack);
        if overflow {
            world.drop_item(TOKEN, OVERFLOW_COUNT)?;
        }
        Ok(Handled::Consumed)
    }

    fn on_use_actor(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        _actor: u64,
    ) -> Result<Handled, String> {
        self.state
            .lock()
            .unwrap()
            .stage(self.active_tx, Pending::ActorUse);
        Ok(Handled::Consumed)
    }

    fn step(&mut self, world: &mut dyn PackWorld, _now_ms: u64) -> Result<(), String> {
        let overflow_at = match self.state.lock().unwrap().overflow {
            OverflowMode::StepAt(pos) => Some(pos),
            _ => None,
        };
        self.state
            .lock()
            .unwrap()
            .stage(self.active_tx, Pending::Step);
        if let Some(pos) = overflow_at {
            world.drop_item_at(pos, TOKEN, OVERFLOW_COUNT)?;
        }
        Ok(())
    }
}
