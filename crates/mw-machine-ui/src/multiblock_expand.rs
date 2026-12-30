//! 多方块平行扩容建议计算器。
//!
//! 按输入仓、能量仓容量与共享结构壁复用情况，估算在不推倒重建的前提下
//! 追加仓位与共享壁板所能获得的并发收益。

/// 当前限制多方块并发扩容的首要瓶颈。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExpansionBottleneck {
    /// 已达目标并发或无需扩容。
    None,
    /// 输入仓数量不足。
    InputHatch,
    /// 能量仓供电容量不足。
    EnergyHatch,
    /// 输入仓与能量仓同时需要补充。
    Both,
}

/// 多方块扩容规划输入参数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionSpec {
    /// 多方块装置名称。
    pub name: String,
    /// 基础单机并发批次。
    pub base_parallel: u32,
    /// 当前输入仓数量。
    pub current_input_hatches: u32,
    /// 当前能量仓数量。
    pub current_energy_hatches: u32,
    /// 每并发所需的输入仓数量（最小按 1 计）。
    pub hatches_per_parallel: u32,
    /// 每并发功耗。
    pub power_per_parallel: u64,
    /// 单个能量仓额定供电容量。
    pub energy_hatch_capacity: u64,
    /// 每新增 1 个并列单元可复用的共享结构壁砌块数。
    pub shared_wall_cells: u32,
    /// 单个独立单元的结构壁砌块总数。
    pub unit_shell_cells: u32,
    /// 玩家期望达到的目标并发数。
    pub target_parallel: u32,
    /// 是否支持管道直连流体、无需手工容器。
    pub supports_pipe_direct: bool,
}

/// 多方块平行扩容建议输出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExpansionAdvice {
    /// 当前实际可达最大并发（受输入仓与能量仓约束）。
    pub current_parallel: u32,
    /// 目标并发。
    pub target_parallel: u32,
    /// 预计新增并发数。
    pub parallel_gain: u32,
    /// 需要追加的输入仓数量。
    pub add_input_hatches: u32,
    /// 需要追加的能量仓数量。
    pub add_energy_hatches: u32,
    /// 通过共享结构壁节省的砌块数。
    pub saved_shell_cells: u32,
    /// 扩容实际需要新增的结构壁砌块数。
    pub net_new_shell_cells: u32,
    /// 相对当前并发的吞吐量百分比。
    pub throughput_ratio_percent: u32,
    /// 首要瓶颈类型。
    pub bottleneck: ExpansionBottleneck,
    /// 是否支持管道直连流体。
    pub pipe_direct: bool,
}

impl ExpansionAdvice {
    /// 生成面向玩家的中文扩容建议摘要。
    pub fn summary(&self) -> String {
        let pipe = if self.pipe_direct {
            "支持管线直连"
        } else {
            "需容器转运"
        };
        if self.parallel_gain == 0 {
            return format!(
                "当前并发已达 {}（吞吐 100%），无需扩容 · {pipe}",
                self.current_parallel
            );
        }
        format!(
            "并发 {} → {}（+{}，吞吐 {}%）· 需补输入仓 {}、能量仓 {} · 共享壁节省 {} 块，净增 {} 块 · {pipe}",
            self.current_parallel,
            self.target_parallel,
            self.parallel_gain,
            self.throughput_ratio_percent,
            self.add_input_hatches,
            self.add_energy_hatches,
            self.saved_shell_cells,
            self.net_new_shell_cells,
        )
    }
}

/// 计算从当前配置扩展至目标并发所需的仓位增量与共享结构壁收益。
pub fn advise_expansion(spec: &ExpansionSpec) -> ExpansionAdvice {
    let hatches_per = spec.hatches_per_parallel.max(1);
    let cap_by_input = spec.current_input_hatches / hatches_per;
    let cap_by_energy = if spec.power_per_parallel == 0 {
        u32::MAX
    } else {
        let total_power =
            u128::from(spec.current_energy_hatches) * u128::from(spec.energy_hatch_capacity);
        (total_power / u128::from(spec.power_per_parallel)).min(u128::from(u32::MAX)) as u32
    };
    let current_parallel = spec
        .base_parallel
        .max(1)
        .min(cap_by_input.max(1))
        .min(cap_by_energy.max(1));
    let target_parallel = spec.target_parallel.max(current_parallel);
    let parallel_gain = target_parallel.saturating_sub(current_parallel);

    let need_input = target_parallel.saturating_mul(hatches_per);
    let add_input_hatches = need_input.saturating_sub(spec.current_input_hatches);

    let need_power = u128::from(target_parallel) * u128::from(spec.power_per_parallel);
    let need_energy = if spec.energy_hatch_capacity == 0 || need_power == 0 {
        0
    } else {
        need_power
            .div_ceil(u128::from(spec.energy_hatch_capacity))
            .min(u128::from(u32::MAX)) as u32
    };
    let add_energy_hatches = need_energy.saturating_sub(spec.current_energy_hatches);

    let saved_per_unit = spec.shared_wall_cells.min(spec.unit_shell_cells);
    let saved_shell_cells = parallel_gain.saturating_mul(saved_per_unit);
    let gross_shell_cells = parallel_gain.saturating_mul(spec.unit_shell_cells);
    let net_new_shell_cells = gross_shell_cells.saturating_sub(saved_shell_cells);

    let throughput_ratio_percent = ((u128::from(target_parallel) * 100)
        / u128::from(current_parallel.max(1)))
    .min(u128::from(u32::MAX)) as u32;

    let bottleneck = match (add_input_hatches > 0, add_energy_hatches > 0) {
        (false, false) => ExpansionBottleneck::None,
        (true, false) => ExpansionBottleneck::InputHatch,
        (false, true) => ExpansionBottleneck::EnergyHatch,
        (true, true) => ExpansionBottleneck::Both,
    };

    ExpansionAdvice {
        current_parallel,
        target_parallel,
        parallel_gain,
        add_input_hatches,
        add_energy_hatches,
        saved_shell_cells,
        net_new_shell_cells,
        throughput_ratio_percent,
        bottleneck,
        pipe_direct: spec.supports_pipe_direct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn advises_hatches_and_shared_wall_savings() {
        let spec = ExpansionSpec {
            name: "多方块反应釜".into(),
            base_parallel: 4,
            current_input_hatches: 2,
            current_energy_hatches: 1,
            hatches_per_parallel: 1,
            power_per_parallel: 120,
            energy_hatch_capacity: 240,
            shared_wall_cells: 9,
            unit_shell_cells: 26,
            target_parallel: 4,
            supports_pipe_direct: true,
        };
        let advice = advise_expansion(&spec);
        assert_eq!(advice.current_parallel, 2);
        assert_eq!(advice.parallel_gain, 2);
        assert_eq!(advice.add_input_hatches, 2);
        assert_eq!(advice.add_energy_hatches, 1);
        assert_eq!(advice.saved_shell_cells, 18);
        assert_eq!(advice.net_new_shell_cells, 34);
        assert_eq!(advice.throughput_ratio_percent, 200);
        assert_eq!(advice.bottleneck, ExpansionBottleneck::Both);
        assert!(advice.pipe_direct);
        assert!(advice.summary().contains("共享壁节省 18 块"));
    }

    #[test]
    fn balanced_when_already_at_target() {
        let spec = ExpansionSpec {
            name: "多方块电解槽".into(),
            base_parallel: 2,
            current_input_hatches: 4,
            current_energy_hatches: 2,
            hatches_per_parallel: 1,
            power_per_parallel: 100,
            energy_hatch_capacity: 200,
            shared_wall_cells: 6,
            unit_shell_cells: 20,
            target_parallel: 2,
            supports_pipe_direct: true,
        };
        let advice = advise_expansion(&spec);
        assert_eq!(advice.parallel_gain, 0);
        assert_eq!(advice.bottleneck, ExpansionBottleneck::None);
        assert_eq!(advice.saved_shell_cells, 0);
        assert_eq!(advice.throughput_ratio_percent, 100);
    }
}
