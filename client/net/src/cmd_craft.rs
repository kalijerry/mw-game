//! 合成、清格、丢出、创造取物、容器、铭刻与带朝向放置的命令映射：主线程的 [`SessionCmd`] 到线上的 [`AuthorityCommand`]。

use crate::{AuthorityCommand, SessionCmd};
use mw_world::Coord;

/// BOM 自底向上一键连锁合成的会话命令载荷。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChainCraftCmd {
    /// 合成格边长，2（随身）或 3（工作台）。
    pub dim: u8,
    /// 自底向上拓扑有序步骤：`(稳定配方标识, 执行次数)`。
    pub steps: Vec<(String, u32)>,
    /// 候选邻近/打开容器世界坐标列表（至多 8 个）。
    pub containers: Vec<[Coord; 3]>,
    /// 是否复用背包与容器中已有的中间产物。
    pub reuse_held: bool,
}

impl SessionCmd {
    /// 只在合成类命令上调用，其余原样走通用映射。
    pub(crate) fn craft_authority(self) -> AuthorityCommand {
        match self {
            Self::Craft { dim, mode } => AuthorityCommand::Craft { dim, mode },
            Self::FillGrid {
                recipe_id,
                dim,
                mode,
                containers,
            } => AuthorityCommand::FillGrid {
                recipe_id,
                dim,
                mode,
                containers,
            },
            Self::ChainCraft(c) => AuthorityCommand::ChainCraft {
                dim: c.dim,
                steps: c.steps,
                containers: c.containers,
                reuse_held: c.reuse_held,
            },
            Self::GridClear => AuthorityCommand::GridClear,
            Self::Container {
                pos,
                kind,
                slot,
                count,
                expect_rev,
            } => AuthorityCommand::Container {
                pos,
                kind,
                slot,
                count,
                expect_rev,
            },
            Self::Enchant(cmd) => AuthorityCommand::Enchant(cmd),
            Self::Throw { from, count, aim } => AuthorityCommand::Throw { from, count, aim },
            Self::Palette { item, button } => AuthorityCommand::Palette { item, button },
            Self::PickBlock {
                pos,
                with_data,
                slot,
            } => AuthorityCommand::PickBlock {
                pos,
                with_data,
                slot,
            },
            // 区块修订 0 表示不核对。
            Self::UseBlock {
                pos,
                face,
                hand,
                look,
            } => AuthorityCommand::Use {
                pos,
                face,
                hand,
                look,
                expect_chunk_rev: 0,
            },
            other => other.into_authority(),
        }
    }
}
