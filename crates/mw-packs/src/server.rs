//! 服务端玩法包接口：包自己声明内容，并在权威服务器上接管玩家对方块的操作。
//!
//! 只有权威服务端（独服与单机进程内的本地服）调用这里。包看得见的只有本模块的类型和
//! `mw-runtime`、`mw-items`、`mw-world`，世界状态经 [`PackWorld`] 访问。
//! 打生物、用生物和固定步长回调尚未开放。

use crate::ActorKind;
use mw_items::{Catalog, DataError};
use mw_runtime::{PackManifest, PackPlan};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use std::sync::{Arc, Mutex, MutexGuard};

/// 包对一次操作的答复。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    /// 不管这次操作，继续问下一个包，最后走默认行为。
    Ignored,
    /// 这个包处理了：后面的包不再问，默认行为跳过。
    Consumed,
}

/// 回调访问世界的唯一入口，由服务端实现，只对应这一次操作。
///
/// 掉落与提示先记下，整次操作通过后才生效；操作被拒时全部丢弃。
pub trait PackWorld {
    /// `at` 处的方块名（操作发生前的状态）；区块没有载入时为 `None`。
    fn block(&self, at: BlockPos) -> Option<String>;

    /// 在被操作的方块处掉出 `count` 个键为 `key` 的物品。
    ///
    /// # Errors
    ///
    /// 物品键未登记、数量为 0 或本服停用了掉落物时返回原因。
    fn drop_item(&mut self, key: &str, count: u32) -> Result<(), String>;

    /// 给发起操作的玩家发一条提示。
    fn tell(&mut self, message: &str);
}

/// 一个编译期装配的服务端玩法包。
///
/// 回调返回 `Err` 时整次操作被拒绝，世界、背包与掉落都不改，原因回给玩家并记日志。
/// 包自己内部的状态不会回滚，应在确定返回 `Ok` 之后再改。回调返回 `Consumed` 或
/// `Ignored` 之后，服务端仍可能因为掉落放不下等原因拒绝这次操作。
pub trait ServerPack: Send {
    /// 静态清单。标识不能和内置包重复；它进存档记录和联机握手。
    fn manifest(&self) -> PackManifest;

    /// 登记本包的方块，接在内置包之后。只支持单格方块（不带状态族和整机角色），
    /// 名字不能和已有方块重复。
    ///
    /// # Errors
    ///
    /// 登记失败的原因，开服随之失败。
    fn register_blocks(&self, _registry: &mut Registry) -> Result<(), String> {
        Ok(())
    }

    /// 追加本包的物品与配方，接在内置包之后，旧编号不变。物品键用 `包名:名称`。
    /// 不支持 `insert_before`。
    ///
    /// # Errors
    ///
    /// 声明无效时返回 [`DataError`]，开服随之失败。
    fn append_items(&self, _catalog: &mut Catalog) -> Result<(), DataError> {
        Ok(())
    }

    /// 本包在生物域登记的种类，接在内置包之后。
    fn actor_kinds(&self) -> Vec<ActorKind> {
        Vec::new()
    }

    /// 玩家 `player` 用主手右键了 `at` 处方块的 `face` 面（0..=5：+x、-x、+y、-y、+z、-z）。
    /// 权限、领地、触达和视线已经核对过。`Consumed` 时不再放置或使用手里的东西。
    ///
    /// # Errors
    ///
    /// 拒绝这次操作的原因。
    fn on_use_block(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        _at: BlockPos,
        _face: u8,
    ) -> Result<Handled, String> {
        Ok(Handled::Ignored)
    }

    /// 玩家 `player` 即将挖掉 `at` 处名为 `block` 的方块，默认规则已核对通过。
    /// `Consumed` 时方块照样拆掉，但不产出默认掉落；容器里的东西仍归还。
    ///
    /// # Errors
    ///
    /// 拒绝这次操作的原因。
    fn on_break_block(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        _at: BlockPos,
        _block: &str,
    ) -> Result<Handled, String> {
        Ok(Handled::Ignored)
    }
}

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
