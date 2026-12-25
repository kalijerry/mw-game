//! 服务端玩法包接口：包自己声明内容，并在权威服务器上接管玩家对方块和生物的操作。
//!
//! 只有权威服务端（独服与单机进程内的本地服）调用这里。包看得见的只有本模块的类型和
//! `mw-runtime`、`mw-items`、`mw-world`，世界状态经 [`PackWorld`] 访问。

use crate::ActorKind;
use mw_items::{Catalog, DataError};
use mw_runtime::PackManifest;
use mw_world::{BlockPos, Registry};

mod set;
mod tx;
mod world;

pub use set::ServerPacks;
pub use tx::{PackTx, PendingTx};
pub use world::{PackActor, PackWorld};

/// 包对一次操作的答复。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handled {
    /// 不管这次操作，继续问下一个包，最后走默认行为。
    Ignored,
    /// 这个包处理了：后面的包不再问，默认行为跳过。
    Consumed,
}

/// 一个编译期装配的服务端玩法包。
///
/// 每次操作或固定步长都走两阶段生命周期：宿主先调用 [`Self::begin`]，再调用回调。
/// 若回调返回 `Err`，或随后宿主因掉落溢出、背包已满等原因拒绝整次操作（包括返回
/// `Consumed` 或 `Ignored` 之后），宿主会调用 [`Self::rollback`]（通过丢弃或显式回滚
/// [`PendingTx`]）；只有在宿主确认提交成功后才会调用 [`Self::commit`]。
/// 需要与世界账目保持一致的私有状态应在 `begin..commit` 之间暂存，在 `commit` 落实、
/// 在 `rollback` 丢弃。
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

    /// 本包在生物域登记的种类，接在内置包之后。生物台账只收 `base:` 命名空间的名字，
    /// 不能和已有种类重名。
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

    /// 玩家 `player` 左键打了生物 `actor`。触达、视线（没有方块挡在前面）和挥击冷却已经
    /// 核对过。`Consumed` 时不再结算默认伤害，并算一次挥击进入冷却。
    ///
    /// # Errors
    ///
    /// 拒绝这次操作的原因。
    fn on_attack_actor(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        _actor: u64,
    ) -> Result<Handled, String> {
        Ok(Handled::Ignored)
    }

    /// 玩家 `player` 对生物 `actor` 按了使用键。触达与视线已经核对过。
    /// `Consumed` 时跳过默认的照料或喂食。
    ///
    /// # Errors
    ///
    /// 拒绝这次操作的原因。
    fn on_use_actor(
        &mut self,
        _world: &mut dyn PackWorld,
        _player: u64,
        _actor: u64,
    ) -> Result<Handled, String> {
        Ok(Handled::Ignored)
    }

    /// 每个固定步长、每个维度调一次，`now_ms` 是游戏时间。世界暂停时不调。
    ///
    /// # Errors
    ///
    /// 原因记日志，本包这一步记下的改动全部丢弃。
    fn step(&mut self, _world: &mut dyn PackWorld, _now_ms: u64) -> Result<(), String> {
        Ok(())
    }

    /// 开始一次操作或步长事务；紧随其后宿主会调用对应回调，并在末尾成对调用
    /// [`Self::commit`] 或 [`Self::rollback`]。
    fn begin(&mut self, _tx: PackTx) {}

    /// 宿主已确认提交本次事务（世界、背包与掉落均已落实）。
    fn commit(&mut self, _tx: PackTx) {}

    /// 回调返回错误或宿主拒绝整次操作时调用，请丢弃 `tx` 期间暂存的私有改动。
    fn rollback(&mut self, _tx: PackTx) {}
}
