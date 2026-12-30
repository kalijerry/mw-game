//! 温室槽的只读环境诊断。

use super::{Climate, GhStock, Greenhouse, Phase, Space};
use crate::{check_crop_env, CropEnvInput, CropEnvIssue, CropTable};
use mw_genome::EnvMiss;

/// 继续生长或收获所缺的环境条件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GhCondition {
    /// 水量不足以启动整槽的下一阶段。
    Water,
    /// 温度低于耐受下限。
    TempLow,
    /// 温度高于耐受上限。
    TempHigh,
    /// 湿度低于耐受下限。
    HumidLow,
    /// 湿度高于耐受上限。
    HumidHigh,
    /// 肥料和共享养分池不足。
    Nutrient,
    /// 缺少第一阶段需要的基质。
    Substrate,
    /// 预计收获物无法存放。
    OutputSpace,
}

/// 一个已种槽位的环境和产量读数。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhSlotDiagnostic {
    /// 该槽当前确实在等待恢复。
    pub stalled: bool,
    /// 以当前环境和库存开始下一阶段或收获时的缺项。
    pub conditions: Vec<GhCondition>,
    /// 性状与收获模块叠加后的产量百分比。
    pub yield_percent: u32,
    /// 按当前性状、模块和累计余量预计收获会触及产物上限。
    pub capped: bool,
}

impl Greenhouse {
    /// 读取已种槽的条件。每槽独立比对当前共享库存，按现状提示可用量。
    pub fn diagnostics(
        &self,
        base: Climate,
        stock: &GhStock,
        table: &CropTable,
        pacing_percent: u32,
        yield_bonus_points: u32,
        output: &dyn Space,
    ) -> Vec<GhSlotDiagnostic> {
        let climate = base.shifted(self.shift.0, self.shift.1);
        let nutrient = u64::from(self.pool) + u64::from(stock.fertilizer) * 100;
        self.slots
            .iter()
            .flatten()
            .filter_map(|slot| {
                let growth = &slot.growth;
                let def = table.defs.get(usize::from(growth.crop))?;
                let mut next = growth.clone();
                next.complete(def);
                let first_stage = next.stage == 1 || next.phase == Phase::Ripe;
                let payout = next.reap_bonus(def, slot.count, yield_bonus_points);
                let output_shortage = output.short_by(&[(&def.produce, payout.items)]);
                let env = CropEnvInput {
                    climate,
                    lit: true,
                    watered: stock.water_micro >= slot.water_need(),
                    nutrient: u32::try_from(nutrient / u64::from(slot.count)).unwrap_or(u32::MAX),
                    below2: slot.substrate.as_deref(),
                    output_shortage: &output_shortage,
                    pacing_percent,
                    yield_bonus_points,
                };
                let report = check_crop_env(table, growth.crop, growth.traits, &env)?;
                let mut conditions = Vec::new();
                for issue in report.issues {
                    match issue {
                        CropEnvIssue::Dry => conditions.push(GhCondition::Water),
                        CropEnvIssue::Climate(misses) => {
                            conditions.extend(misses.into_iter().map(|miss| match miss {
                                EnvMiss::TempLow(_) => GhCondition::TempLow,
                                EnvMiss::TempHigh(_) => GhCondition::TempHigh,
                                EnvMiss::HumidLow(_) => GhCondition::HumidLow,
                                EnvMiss::HumidHigh(_) => GhCondition::HumidHigh,
                            }));
                        }
                        CropEnvIssue::Nutrient { .. } => conditions.push(GhCondition::Nutrient),
                        CropEnvIssue::Substrate { .. } if first_stage => {
                            conditions.push(GhCondition::Substrate);
                        }
                        CropEnvIssue::OutputSpace(_) => conditions.push(GhCondition::OutputSpace),
                        CropEnvIssue::Dark | CropEnvIssue::Substrate { .. } => {}
                    }
                }
                Some(GhSlotDiagnostic {
                    stalled: slot.blocked.is_some(),
                    conditions,
                    yield_percent: report.yield_percent,
                    capped: payout.discarded > 0,
                })
            })
            .collect()
    }
}
