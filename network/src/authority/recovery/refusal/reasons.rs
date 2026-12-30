//! 把命令执行的错误归到 [`RefuseRule`] 上。

use super::{Refusal, RefuseRule};
use mw_mod_terrain::{BED_NO_ROOM, NO_ROOM};
use mw_runtime::action::Reject;

/// 基础规则用固定文字说明的拒绝，认得出的归类。文字由对应规则给出，改那边要改这里；
/// `tests/live_actions` 从服务端整条链路核对常见几种。
fn invalid(why: &str) -> RefuseRule {
    use RefuseRule as R;
    match why {
        "目标格已被占用" | "门的上半格已被占用" => R::TargetOccupied,
        "目标格已是相同方块" => R::SameBlock,
        "放置的方块无效" | "手持物不可放置" | "占位方块未登记" => {
            R::NotPlaceable
        }
        "只能放在水里" => R::NeedsWater,
        "放置朝向无效" | "床只能从床尾放置" | "这里叠不上" => R::BadFacing,
        "冒险模式无法在此方块上放置" => R::NoAccess,
        "拾取冷却中" => R::Cooldown,
        NO_ROOM | BED_NO_ROOM => R::NoRoom,
        _ if why.starts_with("需要先") => R::Locked,
        _ => R::Unknown,
    }
}

impl Refusal {
    /// 从命令执行的错误里取原因：直接带着的、基础规则的 [`Reject`]，其余记为未归类。
    pub(in crate::authority) fn from_error(error: &anyhow::Error) -> Self {
        if let Some(found) = error.downcast_ref::<Self>() {
            return *found;
        }
        let Some(reject) = error.downcast_ref::<Reject>() else {
            eprintln!("mw-network: command refused: {error:#}");
            return Self::default();
        };
        match reject {
            Reject::Stale {
                expected, actual, ..
            } => Self {
                actual: *actual as i64,
                limit: *expected as i64,
                ..Self::of(RefuseRule::Stale)
            },
            Reject::OutOfReach => Self::of(RefuseRule::OutOfReach),
            Reject::NoLineOfSight => Self::of(RefuseRule::NoSight),
            Reject::WrongTool => Self::of(RefuseRule::WrongTool),
            Reject::NoSpace { short, .. } => Self {
                actual: i64::from(*short),
                ..Self::of(RefuseRule::NoSpace)
            },
            Reject::Denied => Self::of(RefuseRule::NoAccess),
            Reject::Missing => Self::of(RefuseRule::Missing),
            Reject::Invalid(why) if invalid(why) != RefuseRule::Unknown => Self::of(invalid(why)),
            other => {
                eprintln!("mw-network: command refused: {other}");
                Self::default()
            }
        }
    }
}
