//! 区域清理与替换的默认护箱策略：默认跳过储物箱与机器本体，显式开启后才允许拆除。
//!
//! 全部为无副作用的纯判定，不依赖时间或宿主类型。

use super::Op;

/// 需要默认保护的方块类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProtectedKind {
    /// 储物箱、保险柜等带物品的容器。
    Container,
    /// 机器本体。
    Machine,
}

/// 区域清理与替换的护箱开关。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClearGuard {
    /// 是否允许拆除受保护的容器与机器；默认 `false`（跳过不拆）。
    pub allow_protected: bool,
}

impl Default for ClearGuard {
    fn default() -> Self {
        Self {
            allow_protected: false,
        }
    }
}

/// 单格在区域清理或替换中的处置结论。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClearDecision {
    /// 按正常规则处理该格。
    Proceed,
    /// 跳过该格，保留原有容器或机器不变。
    SkipProtected(ProtectedKind),
}

/// 按操作类型与护箱开关决定单格是否允许拆除或替换。
///
/// 只有 `Op::Clear` 与 `Op::Replace` 会破坏现有非空方块；
/// 当 `guard.allow_protected` 为 `false` 且该格属于容器或机器时返回跳过。
pub fn decide_clear_cell(
    op: Op,
    protected: Option<ProtectedKind>,
    guard: ClearGuard,
) -> ClearDecision {
    if guard.allow_protected || !matches!(op, Op::Clear | Op::Replace) {
        return ClearDecision::Proceed;
    }
    match protected {
        Some(kind) => ClearDecision::SkipProtected(kind),
        None => ClearDecision::Proceed,
    }
}

/// 一次区域作业中被护箱规则跳过的分类计数。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClearSkipCount {
    /// 跳过的容器格数。
    pub containers: u64,
    /// 跳过的机器格数。
    pub machines: u64,
}

impl ClearSkipCount {
    /// 记录一次跳过。
    pub fn record(&mut self, kind: ProtectedKind) {
        match kind {
            ProtectedKind::Container => self.containers += 1,
            ProtectedKind::Machine => self.machines += 1,
        }
    }

    /// 跳过的受保护格总数。
    pub fn total(&self) -> u64 {
        self.containers + self.machines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_guard_skips_containers_and_machines_on_clear_and_replace() {
        let guard = ClearGuard::default();
        assert!(!guard.allow_protected);
        for op in [Op::Clear, Op::Replace] {
            assert_eq!(
                decide_clear_cell(op, Some(ProtectedKind::Container), guard),
                ClearDecision::SkipProtected(ProtectedKind::Container)
            );
            assert_eq!(
                decide_clear_cell(op, Some(ProtectedKind::Machine), guard),
                ClearDecision::SkipProtected(ProtectedKind::Machine)
            );
            assert_eq!(decide_clear_cell(op, None, guard), ClearDecision::Proceed);
        }
        for op in [Op::Fill, Op::Copy, Op::Paste] {
            assert_eq!(
                decide_clear_cell(op, Some(ProtectedKind::Container), guard),
                ClearDecision::Proceed
            );
        }
    }

    #[test]
    fn explicit_override_allows_clearing_protected_cells() {
        let guard = ClearGuard {
            allow_protected: true,
        };
        for op in [Op::Clear, Op::Replace] {
            assert_eq!(
                decide_clear_cell(op, Some(ProtectedKind::Container), guard),
                ClearDecision::Proceed
            );
            assert_eq!(
                decide_clear_cell(op, Some(ProtectedKind::Machine), guard),
                ClearDecision::Proceed
            );
        }
    }

    #[test]
    fn skip_count_tracks_each_kind_and_total() {
        let mut count = ClearSkipCount::default();
        count.record(ProtectedKind::Container);
        count.record(ProtectedKind::Machine);
        count.record(ProtectedKind::Container);
        assert_eq!((count.containers, count.machines, count.total()), (2, 1, 3));
    }
}
