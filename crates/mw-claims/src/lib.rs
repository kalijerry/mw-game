//! 领地权限与回家传送。
//!
//! Claim permissions and home travel on caller-supplied game time.
#![forbid(unsafe_code)]
#![warn(missing_docs)]
mod claims;
mod home;
mod save;
mod team;
pub mod tools_claims_and_homes_later;
pub use home::*;
use mw_world::{BlockPos, Coord};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// 玩家编号。
pub type PlayerId = u64;
/// 队伍编号。
pub type TeamId = u32;
/// 每名正式成员贡献的基础圈地额度（区块数）。
pub const BASE_QUOTA: u32 = 16;

/// 区块列坐标。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Col {
    /// 区块 X 坐标。
    pub x: Coord,
    /// 区块 Z 坐标。
    pub z: Coord,
}
impl Col {
    /// 返回方块坐标所属的区块列。
    pub fn of(p: BlockPos) -> Self {
        let c = p.chunk();
        Self { x: c.x, z: c.z }
    }
}
/// 玩家在领地上的权限档位，按从低到高排序。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Tier {
    /// 非本队玩家（其他）。
    Other,
    /// 受邀访客。
    Guest,
    /// 正式成员。
    Member,
}
/// 领地权限检查所覆盖的操作类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// 查看领地内容。
    View,
    /// 开关门。
    OpenDoor,
    /// 使用公共终端。
    UsePublicTerminal,
    /// 打开箱子。
    OpenChest,
    /// 操作机器。
    UseMachine,
    /// 使用物品，最低档位可由队伍设置调整。
    UseItem,
    /// 放置方块。
    Place,
    /// 破坏方块。
    Break,
}

fn minimum(a: Action) -> Tier {
    match a {
        Action::View => Tier::Other,
        Action::OpenDoor | Action::UsePublicTerminal => Tier::Guest,
        _ => Tier::Member,
    }
}
/// 按默认最低权限判断档位 `t` 是否允许执行操作 `a`。
pub fn tier_allows(t: Tier, a: Action) -> bool {
    t >= minimum(a)
}
/// One claimed chunk column projected into block coordinates for read-only map views.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClaimRect {
    /// Minimum block X coordinate (`chunk_x * CHUNK_SIZE`).
    pub x: Coord,
    /// Minimum block Z coordinate (`chunk_z * CHUNK_SIZE`).
    pub z: Coord,
    /// Width in blocks along X.
    pub w: i32,
    /// Height in blocks along Z.
    pub h: i32,
    /// Owning team display name.
    pub name: String,
}

/// 队伍领地的策略开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flags {
    /// 是否禁止在领地内生成敌对生物。
    pub no_hostile_spawn: bool,
    /// 使用物品所需的最低权限档位。
    pub use_item_min: Tier,
    /// 是否允许玩家自由加入本队。
    pub free_join: bool,
    /// 是否向非本队玩家公开展示本队领地矩形。
    #[serde(default)]
    pub public: bool,
}
impl Default for Flags {
    fn default() -> Self {
        Self {
            no_hostile_spawn: true,
            use_item_min: Tier::Member,
            free_join: false,
            public: false,
        }
    }
}
/// 圈地或取消圈地失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum ClaimError {
    /// 目标区块已被其他队伍占领。
    Taken {
        /// 占领该区块的队伍编号。
        by: TeamId,
    },
    /// 超出队伍可用圈地额度。
    OverQuota {
        /// 当前已用区块数。
        used: u32,
        /// 当前额度上限（区块数）。
        cap: u32,
    },
    /// 操作者不在任何队伍中。
    NotInTeam,
    /// 操作者不是正式成员或目标区块不属于本队。
    NotOwner,
}
/// 队伍管理操作失败的原因。
#[derive(Debug, PartialEq, Eq)]
pub enum TeamError {
    /// 玩家已属于某支队伍。
    AlreadyInTeam,
    /// 目标队伍不存在。
    NoSuchTeam,
    /// 操作者不是队伍拥有者。
    NotOwner,
    /// 目标玩家不是该队伍成员。
    NotMember,
    /// 不能对队伍拥有者执行此操作。
    IsOwner,
    /// 指定的权限档位无效。
    InvalidTier,
    /// 队伍未开启自由加入。
    Closed,
    /// 队伍编号或成员计数已达上限。
    Exhausted,
}
/// 领地权限检查结果。
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// 允许执行。
    Allow,
    /// 拒绝执行，并附带原因。
    Deny(DenyReason),
}
/// 领地权限拒绝原因。
#[derive(Debug, PartialEq, Eq)]
pub enum DenyReason {
    /// 权限档位不足。
    NeedTier {
        /// 当前档位。
        have: Tier,
        /// 所需最低档位。
        need: Tier,
    },
    /// 目标位置归其他队伍所有。
    ClaimedBy(TeamId),
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Team {
    owner: PlayerId,
    name: String,
    flags: Flags,
    #[serde(skip)]
    members: u32,
    #[serde(skip)]
    used: u32,
}

/// 队伍、成员关系与领地占有的注册表。
#[derive(Debug, Default)]
pub struct Registry {
    last: TeamId,
    teams: BTreeMap<TeamId, Team>,
    players: BTreeMap<PlayerId, (TeamId, Tier)>,
    claims: BTreeMap<Col, TeamId>,
}
