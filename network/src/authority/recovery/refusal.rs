//! 命令为什么被拒：规则、实际值、上限。随“未执行”一起封存在原操作号下，客户端核账时取回。

use crate::authority::CommandReceipt;
use mw_actions::base::BaseViews;
use mw_coord::Coord;
use mw_runtime::action::Reject;
use std::fmt;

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
}

const RULES: [RefuseRule; 12] = [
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

    /// 给 AI 读的记录字段（总单 mw-diag/1），数值带单位。
    pub fn fields(&self) -> String {
        const NAMES: [&str; 12] = [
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
        ];
        let rule = NAMES[self.rule as usize];
        let (actual, limit) = (self.actual, self.limit);
        let mut out = match self.rule {
            RefuseRule::OutOfReach if limit > 0 => format!(
                "rule={rule} actual={:.2}m limit={:.2}m",
                actual as f64 / 1_000.0,
                limit as f64 / 1_000.0
            ),
            RefuseRule::Cooldown => format!("rule={rule} actual={actual}ms limit={limit}ms"),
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
                Self::cell(eye, pos, views.reach(player)).into()
            }
            _ => reject.into(),
        }
    }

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
            other => {
                eprintln!("mw-network: command refused: {other}");
                Self::default()
            }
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
            RefuseRule::Cooldown => write!(
                f,
                "还在冷却：距上次 {} 毫秒，要求 {} 毫秒",
                self.actual, self.limit
            ),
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
        }
    }
}

impl std::error::Error for Refusal {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_form_round_trips_every_rule() {
        for (i, &rule) in RULES.iter().enumerate() {
            assert_eq!(rule as usize, i);
            let why = Refusal {
                rule,
                actual: -7,
                limit: 9,
                object: 11,
            };
            let sealed = why.sealed();
            assert_eq!(Refusal::decode(&sealed[NOT_EXECUTED.len()..]), why);
        }
        assert_eq!(Refusal::decode(&[]), Refusal::default());
    }

    #[test]
    fn base_rules_keep_their_meaning_through_anyhow() {
        let out = Refusal::from_error(&Reject::OutOfReach.into());
        assert_eq!(out.rule, RefuseRule::OutOfReach);
        let direct = Refusal::reach(4.7, 4.0);
        assert_eq!(Refusal::from_error(&direct.into()), direct);
        assert_eq!(direct.to_string(), "超出触达：距离 4.7，上限 4.0");
        assert_eq!(
            direct.fields(),
            "rule=out_of_reach actual=4.70m limit=4.00m"
        );
    }
}
