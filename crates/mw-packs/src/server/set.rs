//! 开服时注册的一组包，以及按顺序问它们。

use super::{Handled, PackWorld, ServerPack};
use crate::ActorKind;
use mw_items::{Catalog, DataError};
use mw_runtime::{PackManifest, PackPlan};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use std::sync::{Arc, Mutex, MutexGuard};

type Boxed = Box<dyn ServerPack>;

/// 开服时注册的一组自定义包。克隆共享同一批实例。
#[derive(Clone, Default)]
pub struct ServerPacks(Arc<Mutex<Vec<Boxed>>>);

impl std::fmt::Debug for ServerPacks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<_> = self.manifests().iter().map(|m| m.id).collect();
        f.debug_tuple("ServerPacks").field(&ids).finish()
    }
}

impl ServerPacks {
    /// 按给定的包构造。
    pub fn new(packs: Vec<Box<dyn ServerPack>>) -> Self {
        Self(Arc::new(Mutex::new(packs)))
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Boxed>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 包的个数。
    pub fn len(&self) -> usize {
        self.lock().len()
    }

    /// 是否一个包也没有。
    pub fn is_empty(&self) -> bool {
        self.lock().is_empty()
    }

    /// 全部包的清单。
    pub fn manifests(&self) -> Vec<PackManifest> {
        self.lock().iter().map(|p| p.manifest()).collect()
    }

    /// 按装配计划的依赖顺序排好；内容追加和回调都按这个顺序。
    pub fn arrange(&self, plan: &PackPlan) {
        let at = |p: &Boxed| plan.ordered.iter().position(|m| m.id == p.manifest().id);
        self.lock().sort_by_cached_key(at);
    }

    /// 全部包的方块定义，单独一张表（编号只在本表内有效）。
    ///
    /// # Errors
    ///
    /// 包登记失败、重名或用了不支持的方块种类时返回原因。
    pub fn blocks(&self) -> Result<Registry, String> {
        let mut all = Registry::new();
        for pack in self.lock().iter() {
            pack.register_blocks(&mut all)?;
        }
        for i in 0..all.len() as u32 {
            if let Some(def) = all.def(BlockId(i)) {
                if def.state.is_some() || def.body.is_some() {
                    return Err(format!("自定义包只支持单格方块：{}", def.name));
                }
            }
        }
        Ok(all)
    }

    /// 依次追加各包的物品与配方。
    ///
    /// # Errors
    ///
    /// 声明无效或物品键重复时返回 [`DataError`]。
    pub fn append_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        self.lock().iter().try_for_each(|p| p.append_items(catalog))
    }

    /// 全部包的生物种类。
    pub fn actor_kinds(&self) -> Vec<ActorKind> {
        self.lock().iter().flat_map(|p| p.actor_kinds()).collect()
    }

    /// 依次问各包的 [`ServerPack::on_use_block`]，到第一个 `Consumed` 为止。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时返回它的原因。
    pub fn use_block(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        at: BlockPos,
        face: u8,
    ) -> Result<Handled, String> {
        ask(&mut self.lock(), |p| {
            p.on_use_block(world, player, at, face)
        })
    }

    /// 依次问各包的 [`ServerPack::on_break_block`]，到第一个 `Consumed` 为止。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时返回它的原因。
    pub fn break_block(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        at: BlockPos,
        block: &str,
    ) -> Result<Handled, String> {
        ask(&mut self.lock(), |p| {
            p.on_break_block(world, player, at, block)
        })
    }

    /// 依次问各包的 [`ServerPack::on_attack_actor`]，到第一个 `Consumed` 为止。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时返回它的原因。
    pub fn attack_actor(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        actor: u64,
    ) -> Result<Handled, String> {
        ask(&mut self.lock(), |p| {
            p.on_attack_actor(world, player, actor)
        })
    }

    /// 依次问各包的 [`ServerPack::on_use_actor`]，到第一个 `Consumed` 为止。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时返回它的原因。
    pub fn use_actor(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        actor: u64,
    ) -> Result<Handled, String> {
        ask(&mut self.lock(), |p| p.on_use_actor(world, player, actor))
    }

    /// 推进第 `index` 个包一步；各包分开调，一个失败不影响别的。
    ///
    /// # Errors
    ///
    /// 带包标识的失败原因。
    pub fn step(&self, index: usize, world: &mut dyn PackWorld, now_ms: u64) -> Result<(), String> {
        let mut packs = self.lock();
        let Some(pack) = packs.get_mut(index) else {
            return Ok(());
        };
        let id = pack.manifest().id;
        pack.step(world, now_ms)
            .map_err(|why| format!("{id}: {why}"))
    }
}

fn ask(
    packs: &mut [Boxed],
    mut call: impl FnMut(&mut Boxed) -> Result<Handled, String>,
) -> Result<Handled, String> {
    for pack in packs {
        if call(pack)? == Handled::Consumed {
            return Ok(Handled::Consumed);
        }
    }
    Ok(Handled::Ignored)
}
