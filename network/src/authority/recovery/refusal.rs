//! 命令为什么被拒：规则、实际值、上限。随“未执行”一起封存在原操作号下，客户端核账时取回。

use crate::authority::CommandReceipt;
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_runtime::action::Reject;
use std::fmt;

mod reasons;

/// 账本里“未执行”结论的开头，后面可以接一条编码后的 [`Refusal`]。
/// 只存入会话账本，与 28 字节的成功回执无歧义。
pub(in crate::authority) const NOT_EXECUTED: &[u8] = b"refused-v1";

/// 重验原票据、目标授权、操作号及业务体后取得的结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandOutcome {
    /// 操作已执行，返回原始回执。
    Applied(CommandReceipt),
    /// 操作已封存为未执行，附原因。
    NotExecuted(Refusal),
    /// 回执不可用，无法推断执行情况。
    Unknown,
}

/// 被哪条规则挡下。数值是账本与线上格式里的编号，只能在末尾加。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RefuseRule {
    /// 没有归类；原始文字只写在服务端日志里。
    #[default]
    Unknown,
    /// 超出触达距离。实际值与上限单位是毫米。
    OutOfReach,
    /// 还在冷却。实际值是距上次的毫秒数，上限是要求的间隔。
    Cooldown,
    /// 目标已经不在。对象是目标编号。
    TargetGone,
    /// 目标处于无敌时间。对象是目标编号。
    Invulnerable,
    /// 没有权限（区块授权或领地）。
    NoAccess,
    /// 客户端依据的状态过期。实际值是当前修订，上限是客户端预期的修订。
    Stale,
    /// 视线被挡住。
    NoSight,
    /// 工具种类或档位不够。
    WrongTool,
    /// 放不下。实际值是还差的数量。
    NoSpace,
    /// 要操作的东西不存在。
    Missing,
    /// 里面还有东西，不能拆。
    Occupied,
    /// 要放的那一格已经有方块。
    TargetOccupied,
    /// 那一格已经是这种方块。
    SameBlock,
    /// 手里的东西放不成方块。
    NotPlaceable,
    /// 只能放在水里。
    NeedsWater,
    /// 这个朝向放不了。
    BadFacing,
    /// 前置条件还没达成（研究、团队进度）。
    Locked,
    /// 占好几格的东西，旁边放不下。
    NoRoom,
    /// 服务端那里的区块还没载入。
    NotLoaded,
    /// 原因已经用聊天消息告诉玩家，客户端不再另弹提示。
    Told,
}

const RULES: [RefuseRule; 21] = [
    RefuseRule::Unknown,
    RefuseRule::OutOfReach,
    RefuseRule::Cooldown,
    RefuseRule::TargetGone,
    RefuseRule::Invulnerable,
    RefuseRule::NoAccess,
    RefuseRule::Stale,
    RefuseRule::NoSight,
    RefuseRule::WrongTool,
    RefuseRule::NoSpace,
    RefuseRule::Missing,
    RefuseRule::Occupied,
    RefuseRule::TargetOccupied,
    RefuseRule::SameBlock,
    RefuseRule::NotPlaceable,
    RefuseRule::NeedsWater,
    RefuseRule::BadFacing,
    RefuseRule::Locked,
    RefuseRule::NoRoom,
    RefuseRule::NotLoaded,
    RefuseRule::Told,
];

/// 一次拒绝的原因。没有数值的规则把 `actual`、`limit` 填零。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Refusal {
    /// 挡下命令的规则。
    pub rule: RefuseRule,
    /// 判定时的实际值，单位见 [`RefuseRule`]。
    pub actual: i64,
    /// 规则允许的值。
    pub limit: i64,
    /// 相关对象的编号，没有为零。
    pub object: u64,
}

impl Refusal {
    const BYTES: usize = 25;

    /// 只有规则、没有数值。
    pub fn of(rule: RefuseRule) -> Self {
        Self {
            rule,
            ..Self::default()
        }
    }

    /// 原因是否已经在聊天里说过。
    pub fn told_in_chat(&self) -> bool {
        self.rule == RefuseRule::Told
    }

    /// 给 AI 读的记录字段（总单 mw-diag/1），数值带单位。
    pub fn fields(&self) -> String {
        const NAMES: [&str; 21] = [
            "unknown",
            "out_of_reach",
            "cooldown",
            "target_gone",
            "invulnerable",
            "no_access",
            "stale",
            "no_sight",
            "wrong_tool",
            "no_space",
            "missing",
            "occupied",
            "target_occupied",
            "same_block",
            "not_placeable",
            "needs_water",
            "bad_facing",
            "locked",
            "no_room",
            "not_loaded",
            "told",
        ];
        let rule = NAMES[self.rule as usize];
        let (actual, limit) = (self.actual, self.limit);
        let mut out = match self.rule {
            RefuseRule::OutOfReach if limit > 0 => format!(
                "rule={rule} actual={:.2}m limit={:.2}m",
                actual as f64 / 1_000.0,
                limit as f64 / 1_000.0
            ),
            RefuseRule::Cooldown if limit > 0 => {
                format!("rule={rule} actual={actual}ms limit={limit}ms")
            }
            RefuseRule::Stale => format!("rule={rule} actual={actual} limit={limit}"),
            RefuseRule::NoSpace => format!("rule={rule} short={actual}"),
            _ => format!("rule={rule}"),
        };
        if self.object != 0 {
            out.push_str(&format!(" obj={}", self.object));
        }
        out
    }

    /// 超出触达：实际距离与上限，单位米。
    pub(in crate::authority) fn reach(distance: f64, limit: f64) -> Self {
        let mm = |v: f64| (v * 1_000.0).round() as i64;
        Self {
            actual: mm(distance),
            limit: mm(limit),
            ..Self::of(RefuseRule::OutOfReach)
        }
    }

    /// 眼位到方块格最近点超出触达。
    pub(in crate::authority) fn cell<P: Into<f64>>(
        eye: [P; 3],
        pos: [Coord; 3],
        limit: f32,
    ) -> Self {
        let eye = eye.map(Into::into);
        let gap = |k: usize| eye[k] - eye[k].clamp(pos[k] as f64, pos[k] as f64 + 1.0);
        let distance = (0..3).map(|k| gap(k).powi(2)).sum::<f64>().sqrt();
        Self::reach(distance, limit.into())
    }

    /// 基础规则的拒绝；超出触达时按目标格补上距离与上限。
    pub(in crate::authority) fn measured(
        reject: Reject,
        views: &BaseViews<'_>,
        player: u64,
        target: Option<[Coord; 3]>,
    ) -> anyhow::Error {
        match (&reject, views.eye(player), target) {
            (Reject::OutOfReach, Some(eye), Some(pos)) => {
                Self::cell(eye, pos, views.block_op_reach(player)).into()
            }
            _ => reject.into(),
        }
    }

    /// 账本里的完整内容：[`NOT_EXECUTED`] 加本条原因。
    pub(in crate::authority) fn sealed(self) -> Vec<u8> {
        let mut out = NOT_EXECUTED.to_vec();
        out.push(self.rule as u8);
        out.extend(self.actual.to_le_bytes());
        out.extend(self.limit.to_le_bytes());
        out.extend(self.object.to_le_bytes());
        out
    }

    /// 解出 [`NOT_EXECUTED`] 之后的部分。空的（崩溃重放补封的）和认不出的记为未归类。
    pub(super) fn decode(tail: &[u8]) -> Self {
        let Ok(raw) = <&[u8; Self::BYTES]>::try_from(tail) else {
            return Self::default();
        };
        let word = |at: usize| {
            let mut w = [0; 8];
            w.copy_from_slice(&raw[at..at + 8]);
            w
        };
        Self {
            rule: RULES.get(usize::from(raw[0])).copied().unwrap_or_default(),
            actual: i64::from_le_bytes(word(1)),
            limit: i64::from_le_bytes(word(9)),
            object: u64::from_le_bytes(word(17)),
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let metres = |mm: i64| mm as f64 / 1_000.0;
        match self.rule {
            RefuseRule::Unknown => f.write_str("服务端拒绝（原因未归类）"),
            RefuseRule::OutOfReach if self.limit > 0 => write!(
                f,
                "超出触达：距离 {:.1}，上限 {:.1}",
                metres(self.actual),
                metres(self.limit)
            ),
            RefuseRule::OutOfReach => f.write_str("超出触达"),
            RefuseRule::Cooldown if self.limit > 0 => write!(
                f,
                "还在冷却：距上次 {} 毫秒，要求 {} 毫秒",
                self.actual, self.limit
            ),
            RefuseRule::Cooldown => f.write_str("还在冷却"),
            RefuseRule::TargetGone => f.write_str("目标已经不在"),
            RefuseRule::Invulnerable => f.write_str("目标处于无敌时间"),
            RefuseRule::NoAccess => f.write_str("没有权限"),
            RefuseRule::Stale => write!(
                f,
                "本地状态过期：依据修订 {}，当前 {}",
                self.limit, self.actual
            ),
            RefuseRule::NoSight => f.write_str("视线被挡住"),
            RefuseRule::WrongTool => f.write_str("工具不符"),
            RefuseRule::NoSpace if self.actual > 0 => write!(f, "放不下，还差 {}", self.actual),
            RefuseRule::NoSpace => f.write_str("放不下"),
            RefuseRule::Missing => f.write_str("要操作的东西不存在"),
            RefuseRule::Occupied => f.write_str("里面还有东西"),
            RefuseRule::TargetOccupied => f.write_str("那一格已经被占了"),
            RefuseRule::SameBlock => f.write_str("那一格已经是这种方块"),
            RefuseRule::NotPlaceable => f.write_str("这件东西放不成方块"),
            RefuseRule::NeedsWater => f.write_str("只能放在水里"),
            RefuseRule::BadFacing => f.write_str("这个朝向放不了"),
            RefuseRule::Locked => f.write_str("还没解锁"),
            RefuseRule::NoRoom => f.write_str("旁边地方不够，整件放不下"),
            RefuseRule::NotLoaded => f.write_str("那里还没载入好"),
            RefuseRule::Told => f.write_str("原因见聊天消息"),
        }
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests;
