//! 开服时注册的一组包，以及按顺序问它们。

use super::tx::{PackTx, PendingTx};
use super::{Handled, PackWorld, ServerPack};
use crate::ActorKind;
use mw_items::{Catalog, DataError};
use mw_runtime::{PackManifest, PackPlan};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

type Boxed = Box<dyn ServerPack>;

/// 开服时注册的一组自定义包。克隆共享同一批实例。
#[derive(Clone)]
pub struct ServerPacks {
    packs: Arc<Mutex<Vec<Boxed>>>,
    next_tx: Arc<AtomicU64>,
}

impl Default for ServerPacks {
    fn default() -> Self {
        Self::new(Vec::new())
    }
}

impl std::fmt::Debug for ServerPacks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let ids: Vec<_> = self.manifests().iter().map(|m| m.id).collect();
        f.debug_tuple("ServerPacks").field(&ids).finish()
    }
}

impl ServerPacks {
    /// 按给定的包构造。
    pub fn new(packs: Vec<Box<dyn ServerPack>>) -> Self {
        Self {
            packs: Arc::new(Mutex::new(packs)),
            next_tx: Arc::new(AtomicU64::new(1)),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Boxed>> {
        self.packs.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn next_tx(&self) -> PackTx {
        PackTx(self.next_tx.fetch_add(1, Ordering::Relaxed))
    }

    pub(super) fn commit_participated(&self, tx: PackTx, indices: &[usize]) {
        let mut packs = self.lock();
        for &idx in indices {
            if let Some(pack) = packs.get_mut(idx) {
                pack.commit(tx);
            }
        }
    }

    pub(super) fn rollback_participated(&self, tx: PackTx, indices: &[usize]) {
        let mut packs = self.lock();
        for &idx in indices.iter().rev() {
            if let Some(pack) = packs.get_mut(idx) {
                pack.rollback(tx);
            }
        }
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
    /// 调用方须在确认操作落地后调用 [`PendingTx::commit`]；丢弃则自动回滚。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时已自动逆序回滚并返回它的原因。
    pub fn use_block(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        at: BlockPos,
        face: u8,
    ) -> Result<(Handled, PendingTx), String> {
        self.ask(|p| p.on_use_block(world, player, at, face))
    }

    /// 依次问各包的 [`ServerPack::on_break_block`]，到第一个 `Consumed` 为止。
    /// 调用方须在确认操作落地后调用 [`PendingTx::commit`]；丢弃则自动回滚。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时已自动逆序回滚并返回它的原因。
    pub fn break_block(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        at: BlockPos,
        block: &str,
    ) -> Result<(Handled, PendingTx), String> {
        self.ask(|p| p.on_break_block(world, player, at, block))
    }

    /// 依次问各包的 [`ServerPack::on_attack_actor`]，到第一个 `Consumed` 为止。
    /// 调用方须在确认操作落地后调用 [`PendingTx::commit`]；丢弃则自动回滚。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时已自动逆序回滚并返回它的原因。
    pub fn attack_actor(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        actor: u64,
    ) -> Result<(Handled, PendingTx), String> {
        self.ask(|p| p.on_attack_actor(world, player, actor))
    }

    /// 依次问各包的 [`ServerPack::on_use_actor`]，到第一个 `Consumed` 为止。
    /// 调用方须在确认操作落地后调用 [`PendingTx::commit`]；丢弃则自动回滚。
    ///
    /// # Errors
    ///
    /// 任一包拒绝时已自动逆序回滚并返回它的原因。
    pub fn use_actor(
        &self,
        world: &mut dyn PackWorld,
        player: u64,
        actor: u64,
    ) -> Result<(Handled, PendingTx), String> {
        self.ask(|p| p.on_use_actor(world, player, actor))
    }

    /// 推进第 `index` 个包一步；各包分开调，一个失败不影响别的。
    /// 返回的 [`PendingTx`] 须在步长副作用落地后提交，否则丢弃时自动回滚。
    ///
    /// # Errors
    ///
    /// 失败时已自动回滚本包并返回带包标识的原因。
    pub fn step(
        &self,
        index: usize,
        world: &mut dyn PackWorld,
        now_ms: u64,
    ) -> Result<PendingTx, String> {
        let tx = self.next_tx();
        let mut packs = self.lock();
        let Some(pack) = packs.get_mut(index) else {
            return Ok(PendingTx::empty(self.clone()));
        };
        let id = pack.manifest().id;
        pack.begin(tx);
        match pack.step(world, now_ms) {
            Ok(()) => Ok(PendingTx::new(self.clone(), tx, vec![index])),
            Err(why) => {
                pack.rollback(tx);
                Err(format!("{id}: {why}"))
            }
        }
    }

    fn ask(
        &self,
        mut call: impl FnMut(&mut Boxed) -> Result<Handled, String>,
    ) -> Result<(Handled, PendingTx), String> {
        let tx = self.next_tx();
        let mut packs = self.lock();
        let mut participated = Vec::new();
        for (index, pack) in packs.iter_mut().enumerate() {
            pack.begin(tx);
            participated.push(index);
            match call(pack) {
                Ok(Handled::Consumed) => {
                    return Ok((
                        Handled::Consumed,
                        PendingTx::new(self.clone(), tx, participated),
                    ));
                }
                Ok(Handled::Ignored) => {}
                Err(why) => {
                    for &idx in participated.iter().rev() {
                        packs[idx].rollback(tx);
                    }
                    return Err(why);
                }
            }
        }
        Ok((
            Handled::Ignored,
            PendingTx::new(self.clone(), tx, participated),
        ))
    }
}
