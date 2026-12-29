//! 蜂箱与蜂个体的环境达标诊断。
//!
//! 复用 [`BeeRules`]、[`Mods`] 与 [`Hive`] 的判定规则，一次性汇总全部
//! 未满足条件及当前产量倍率，供界面直观高亮缺项。

use crate::{BeeRules, BeeStats, Hive, HiveIo, Mods};
use mw_genome::{Accum, Climate, EnvMiss, SiteView, Window};

/// 环境诊断时的蜂箱条件快照。
pub struct BeeEnvInput<'a> {
    /// 蜂箱内是否已放入在位蜂王。
    pub has_queen: bool,
    /// 当前可用功率（瓦）。
    pub power_have: u32,
    /// 当前蜂箱所需功率（瓦）。
    pub power_need: u32,
    /// 当前安装的蜂箱模块。
    pub mods: Mods,
    /// 场地视图（温湿度、群系、附近方块、液体）。
    pub site: &'a dyn SiteView,
    /// 输出空间缺口，空切片表示空间充足。
    pub output_shortage: &'a [(String, u32)],
    /// 额外要校验的开花/伴生方块及半径。
    pub required_blocks: &'a [(String, u8)],
}

/// 单项蜂箱环境缺口或受阻原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BeeEnvIssue {
    /// 未放入蜂王。
    NoQueen,
    /// 供电不足。
    Power {
        /// 当前可用功率（瓦）。
        have: u32,
        /// 所需功率（瓦）。
        need: u32,
    },
    /// 温湿度超出蜂种（含耐受基因与模块平移）的适宜窗口。
    Climate(Vec<EnvMiss>),
    /// 附近缺少所需的开花或伴生方块。
    BloomBlock {
        /// 方块 ID。
        block: String,
        /// 要求检测半径。
        radius: u8,
    },
    /// 输出容器空间不足。
    Space(Vec<(String, u32)>),
}

/// 蜂箱环境达标诊断报告，一次性汇总全部未满足条件及当前产量倍率。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BeeEnvReport {
    /// 所有条件是否全部达标。
    pub ready: bool,
    /// 未满足的条件列表；为空表示可正常运行。
    pub issues: Vec<BeeEnvIssue>,
    /// 叠加模块平移后的实际温湿度。
    pub effective_climate: Climate,
    /// 当前蜂王基因对应的适宜温湿度窗口。
    pub target_window: Window,
    /// 当前有效产量倍率（百分数：工效 + 模块加成）。
    pub yield_percent: u32,
    /// 单个工作周期时长（毫秒）。
    pub cycle_ms: u32,
}

/// 检查指定蜂个体在当前环境与模块下的达标情况，一次性返回全部缺项。
pub fn check_bee_env(rules: &BeeRules, stats: BeeStats, env: &BeeEnvInput<'_>) -> BeeEnvReport {
    let effective_climate = env.site.climate().shifted(env.mods.temp, env.mods.humid);
    let mut issues = Vec::new();

    if !env.has_queen {
        issues.push(BeeEnvIssue::NoQueen);
    }
    if env.power_need != 0 && env.power_have < env.power_need {
        issues.push(BeeEnvIssue::Power {
            have: env.power_have,
            need: env.power_need,
        });
    }
    if let Err(misses) = stats.window.check(effective_climate) {
        issues.push(BeeEnvIssue::Climate(misses));
    }
    for (block, radius) in env.required_blocks {
        if !env.site.block_within(block, *radius) {
            issues.push(BeeEnvIssue::BloomBlock {
                block: block.clone(),
                radius: *radius,
            });
        }
    }
    if !env.output_shortage.is_empty() {
        issues.push(BeeEnvIssue::Space(env.output_shortage.to_vec()));
    }

    BeeEnvReport {
        ready: issues.is_empty(),
        issues,
        effective_climate,
        target_window: stats.window,
        yield_percent: stats.work_percent.saturating_add(env.mods.bonus_percent()),
        cycle_ms: rules.cycle_ms,
    }
}

/// 预览一个实时 [`Hive`] 的环境达标状态，不修改蜂箱内部状态。
pub fn check_hive_env(
    hive: &Hive,
    rules: &BeeRules,
    io: &dyn HiveIo,
    required_blocks: &[(String, u8)],
) -> BeeEnvReport {
    let power_need = if hive.industrial {
        hive.mods.power_w()
    } else {
        0
    };
    let Some(queen) = hive.queen() else {
        let fallback_window = Window {
            temp: 2,
            humid: 1,
            temp_tol: 0,
            humid_tol: 0,
        };
        let mut issues = vec![BeeEnvIssue::NoQueen];
        if power_need != 0 && io.power_w() < power_need {
            issues.push(BeeEnvIssue::Power {
                have: io.power_w(),
                need: power_need,
            });
        }
        return BeeEnvReport {
            ready: false,
            issues,
            effective_climate: io.site().climate().shifted(hive.mods.temp, hive.mods.humid),
            target_window: fallback_window,
            yield_percent: hive.mods.bonus_percent(),
            cycle_ms: rules.cycle_ms,
        };
    };

    let stats = rules.stats(&queen.genome);
    let percent = stats.work_percent + hive.mods.bonus_percent();
    let mut output = Vec::new();
    for p in &rules.species[stats.species].products {
        let mut acc = hive.accs.get(&p.item).copied().unwrap_or_default();
        let n = preview_payout(&mut acc, p.rate_milli, p.cap_items, percent);
        if n > 0 {
            output.push((p.item.as_str(), n));
        }
    }
    if hive.life == 1 {
        if !hive.mods.looped {
            output.push(("base:bee_princess", 1));
        }
        let drones = stats.drones.saturating_sub(u32::from(hive.mods.looped));
        if drones > 0 {
            output.push(("base:bee_drone", drones));
        }
    }
    let shortage = io.space().short_by(&output);

    check_bee_env(
        rules,
        stats,
        &BeeEnvInput {
            has_queen: true,
            power_have: io.power_w(),
            power_need,
            mods: hive.mods,
            site: io.site(),
            output_shortage: &shortage,
            required_blocks,
        },
    )
}

fn preview_payout(acc: &mut Accum, rate_milli: u32, cap_items: Option<u32>, percent: u32) -> u32 {
    if let Some(cap) = cap_items {
        acc.add_capped(rate_milli, percent, cap).items
    } else {
        acc.add(rate_milli, percent, 1)
    }
}
