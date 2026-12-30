//! 定义优化分配器的选项、提示信息、详细结果和错误类型。

use mw_power::{AllocInput, Allocation, Power, TermStatus};

/// Adjacent equal class numbers form a peer group. Smaller numbers go first.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoadClass(
    /// 与输入负载一一对应的非递减分组编号。
    pub Vec<u32>,
);

/// 同优先级供给端（供电端与储能放电口）之间的出力分配策略。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SupplySharing {
    /// 按供给端排序顺序（优先级与稳定下标）优先取电，不主动拉平出力。
    IndexFirst,
    /// 在同优先级供给端之间通过残差转移尽量拉平出力。
    Level,
}

/// 上一周期的调度提示，用于减少负载切换与供电出力抖动。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hint {
    /// Previous load ids, not positions in the current input.
    pub granted: Vec<usize>,
    /// Previous source outputs, or empty when unknown.
    pub source_out: Vec<Power>,
}

/// 整数电网分配器的调度配置。
#[derive(Clone, Debug)]
pub struct Options {
    /// 可选的负载分组编号；为 `None` 时每台负载各自成组并按输入顺序处理。
    pub classes: Option<LoadClass>,
    /// 同优先级供给端的出力分配策略。
    pub sharing: SupplySharing,
    /// Larger groups use stable maximal admission instead of subset search.
    pub exact_limit: usize,
    /// 上一周期的调度提示。
    pub hint: Hint,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            classes: None,
            sharing: SupplySharing::IndexFirst,
            exact_limit: 12,
            hint: Hint::default(),
        }
    }
}

/// 包含公开分配结果与每条链路有向流量的完整求解输出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detailed {
    /// 供外部接口与电网推进使用的公开分配结果。
    pub allocation: Allocation,
    /// Positive in the link.a to link.b direction.
    pub link_flow: Vec<i64>,
}

/// 求解前校验及最小费用路由阶段可能返回的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OptError {
    /// `classes` 长度与负载数不一致，或分组编号未按非递减排列。
    ClassOrder,
    /// 非空的 `hint.source_out` 长度与供电端数量不一致。
    HintLength,
    /// 输入向量长度不一致、拓扑下标越界，或路由阶段无法平衡节点功率、线流超出 `i64`。
    BadIndex,
}

pub(crate) fn validate(i: &AllocInput, opts: &Options) -> Result<(), OptError> {
    let (s, t) = (i.spec, i.topo);
    if let Some(LoadClass(c)) = &opts.classes {
        if c.len() != i.loads.len() || c.windows(2).any(|w| w[0] > w[1]) {
            return Err(OptError::ClassOrder);
        }
    }
    if !opts.hint.source_out.is_empty() && opts.hint.source_out.len() != s.sources.len() {
        return Err(OptError::HintLength);
    }
    if i.source_avail.len() != s.sources.len()
        || t.source_status.len() != s.sources.len()
        || i.store_avail.len() != s.stores.len()
        || i.store_room.len() != s.stores.len()
        || t.store_status.len() != s.stores.len()
        || t.segment_of.len() != s.nodes
        || t.segment_of.iter().any(|&v| v >= t.segment_tier.len())
        || s.links.iter().any(|l| l.a >= s.nodes || l.b >= s.nodes)
        || s.sources
            .iter()
            .zip(&t.source_status)
            .any(|(v, &status)| v.port.node >= s.nodes && status != TermStatus::NoSupply)
        || s.stores
            .iter()
            .zip(&t.store_status)
            .any(|(v, &status)| v.port.node >= s.nodes && status != TermStatus::NoSupply)
    {
        return Err(OptError::BadIndex);
    }
    Ok(())
}
