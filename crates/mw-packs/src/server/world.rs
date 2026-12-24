//! 回调看到世界的入口。

use mw_runtime::ActorPose;
use mw_world::{BlockPos, ChunkPos};

/// 生物台账里的一只活跃生物。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackActor {
    /// 生物编号。
    pub id: u64,
    /// 稳定种类名。
    pub kind: String,
    /// 整数位姿。
    pub pose: ActorPose,
}

/// 回调访问世界的唯一入口，由服务端实现，只对应这一次操作或这一步。
///
/// 掉落、提示与生物移动先记下，回调成功才生效；读生物能看到本次已记下的移动。
pub trait PackWorld {
    /// 正在处理的维度标识。生物编号和坐标只在本维度内有意义。
    fn dimension(&self) -> &str;

    /// `at` 处的方块名（操作发生前的状态）；区块没有载入时为 `None`。
    fn block(&self, at: BlockPos) -> Option<String>;

    /// 按编号查一只活跃生物。
    fn actor(&self, id: u64) -> Option<PackActor>;

    /// 区块 `chunk` 里的活跃生物，按编号升序。
    fn actors_in_chunk(&self, chunk: ChunkPos) -> Vec<PackActor>;

    /// 改一只活跃生物的位姿。
    ///
    /// # Errors
    ///
    /// 生物不存在，或目标区块没有载入时返回原因。
    fn set_actor_pose(&mut self, id: u64, pose: ActorPose) -> Result<(), String>;

    /// 在被操作的方块或生物处掉出 `count` 个键为 `key` 的物品。
    ///
    /// # Errors
    ///
    /// 同 [`PackWorld::drop_item_at`]；固定步长里没有被操作的位置，一律返回原因。
    fn drop_item(&mut self, key: &str, count: u32) -> Result<(), String>;

    /// 在 `at` 处掉出物品。
    ///
    /// # Errors
    ///
    /// 物品键未登记、数量为 0、区块没有载入或本服停用了掉落物时返回原因。
    fn drop_item_at(&mut self, at: BlockPos, key: &str, count: u32) -> Result<(), String>;

    /// 给发起操作的玩家发一条提示；固定步长里没有这个玩家，什么都不做。
    fn tell(&mut self, message: &str);

    /// 给指定玩家发一条提示。
    fn tell_player(&mut self, player: u64, message: &str);
}
