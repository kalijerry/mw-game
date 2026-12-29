//! 作物图鉴查询与环境达标诊断。
//!
//! 直接读取 [`CropTable`] 与其中的突变规则，保证图鉴展示、杂交路径与实际
//! 生长/杂交判定共用同一份数据源，不引入额外配置副本。

use crate::{nutrient_per_stage, stage_ms, tol_bonus, yield_percent, CropTable, Traits};
use mw_genome::{Climate, Cond, EnvMiss, Missing, SiteView, Window};

/// 环境诊断时的农田条件快照。
pub struct CropEnvInput<'a> {
    /// 当前环境温湿度（温室场景应先应用温湿度平移）。
    pub climate: Climate,
    /// 当前位置光照是否达标。
    pub lit: bool,
    /// 当前位置是否已灌溉或湿润。
    pub watered: bool,
    /// 当前土壤养分（温室场景为共享养分池换算值）。
    pub nutrient: u32,
    /// 作物下方两格处的基质方块 ID（若有）。
    pub below2: Option<&'a str>,
    /// 本次收获预期的输出空间缺口，空切片表示空间充足。
    pub output_shortage: &'a [(String, u32)],
    /// 节奏百分比（100 为基准，越小越快）。
    pub pacing_percent: u32,
    /// 额外的产量倍率加成（百分点，例如温室收获模块）。
    pub yield_bonus_points: u32,
}

impl<'a> CropEnvInput<'a> {
    /// 以默认基准节奏与无额外加成构造一份待检测环境。
    pub fn basic(climate: Climate, lit: bool, watered: bool, nutrient: u32) -> Self {
        Self {
            climate,
            lit,
            watered,
            nutrient,
            below2: None,
            output_shortage: &[],
            pacing_percent: 100,
            yield_bonus_points: 0,
        }
    }
}

/// 单项农田环境缺口或受阻原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CropEnvIssue {
    /// 光照不足。
    Dark,
    /// 缺水或未灌溉。
    Dry,
    /// 下方基质方块不符。
    Substrate {
        /// 作物要求的基质方块 ID。
        need: String,
        /// 当前检测到的基质方块 ID。
        have: Option<String>,
    },
    /// 温湿度超出作物（含抗性加成后）的耐受窗口。
    Climate(Vec<EnvMiss>),
    /// 土壤养分不足以启动下一生长阶段。
    Nutrient {
        /// 所需养分。
        need: u32,
        /// 当前养分。
        have: u32,
    },
    /// 输出容器空间不足。
    OutputSpace(Vec<(String, u32)>),
}

/// 农田环境达标诊断报告，一次性汇总全部未满足条件及当前产量倍率。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropEnvReport {
    /// 所有条件是否全部达标。
    pub ready: bool,
    /// 未满足的条件列表；为空表示可以正常推进与收获。
    pub issues: Vec<CropEnvIssue>,
    /// 叠加性状抗性后的实际有效温湿度窗口。
    pub effective_window: Window,
    /// 下一阶段所需养分。
    pub nutrient_need: u32,
    /// 当前性状与节奏下的单阶段时长（毫秒）。
    pub stage_ms: u32,
    /// 当前有效产量倍率（百分数，如 116 表示 1.16 倍）。
    pub yield_percent: u32,
}

/// 检查指定作物在当前环境下的达标情况与全部缺项。
///
/// 与 [`crate::Plot`] 复用同一套 [`Window::check`]、[`tol_bonus`]、
/// [`nutrient_per_stage`]、[`stage_ms`] 和 [`yield_percent`] 规则；
/// 区别在于不会在首个缺项处早退，便于界面一次高亮全部原因。
pub fn check_crop_env(
    table: &CropTable,
    crop: u16,
    traits: Traits,
    env: &CropEnvInput<'_>,
) -> Option<CropEnvReport> {
    let def = table.defs.get(crop as usize)?;
    let effective_window = def.window.widened(tol_bonus(traits.resist));
    let nutrient_need = nutrient_per_stage(traits.growth);
    let mut issues = Vec::new();

    if !env.lit {
        issues.push(CropEnvIssue::Dark);
    }
    if let Some(need) = &def.substrate {
        if env.below2 != Some(need.as_str()) {
            issues.push(CropEnvIssue::Substrate {
                need: need.clone(),
                have: env.below2.map(str::to_owned),
            });
        }
    }
    if let Err(misses) = effective_window.check(env.climate) {
        issues.push(CropEnvIssue::Climate(misses));
    }
    if !env.watered {
        issues.push(CropEnvIssue::Dry);
    }
    if env.nutrient < nutrient_need {
        issues.push(CropEnvIssue::Nutrient {
            need: nutrient_need,
            have: env.nutrient,
        });
    }
    if !env.output_shortage.is_empty() {
        issues.push(CropEnvIssue::OutputSpace(env.output_shortage.to_vec()));
    }

    Some(CropEnvReport {
        ready: issues.is_empty(),
        issues,
        effective_window,
        nutrient_need,
        stage_ms: stage_ms(def.stage_ms, traits.growth, env.pacing_percent),
        yield_percent: yield_percent(traits.fruit).saturating_add(env.yield_bonus_points),
    })
}

/// 图鉴中展示的作物杂交路径，与 [`CropTable::mutations`] 同源。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropCrossPath {
    /// 对应 `table.mutations.rules` 的下标。
    pub rule_index: usize,
    /// 亲本作物下标。
    pub parents: (u16, u16),
    /// 亲本作物 ID。
    pub parent_ids: (String, String),
    /// 目标子代作物下标。
    pub result: u16,
    /// 目标子代作物 ID。
    pub result_id: String,
    /// 基础突变概率（万分比）。
    pub chance: u16,
    /// 杂交环境/方块/液体/地区附加条件。
    pub conds: Vec<Cond>,
}

/// 图鉴中展示的单个作物完整条目。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CropAtlasEntry {
    /// 作物在表中的下标。
    pub index: u16,
    /// 作物 ID。
    pub id: String,
    /// 产出物 ID。
    pub produce: String,
    /// 适宜温湿度窗口（未叠加抗性基因）。
    pub window: Window,
    /// 必需基质方块 ID（若有）。
    pub substrate: Option<String>,
    /// 总生长阶段数。
    pub stages: u8,
    /// 基础单阶段时长（毫秒）。
    pub stage_ms: u32,
    /// 每次收获的基础产量率（千分比）。
    pub rate_milli: u32,
    /// 单次收获上限（若有）。
    pub cap_items: Option<u32>,
    /// 可得到该作物的全部杂交路径。
    pub cross_paths: Vec<CropCrossPath>,
}

fn build_cross_path(table: &CropTable, rule_index: usize) -> Option<CropCrossPath> {
    let rule = table.mutations.rules.get(rule_index)?;
    let alleles = &table.schema.loci[table.mutations.locus].alleles;
    let p0 = alleles.get(rule.parents.0 as usize)?;
    let p1 = alleles.get(rule.parents.1 as usize)?;
    let res = alleles.get(rule.result as usize)?;
    Some(CropCrossPath {
        rule_index,
        parents: rule.parents,
        parent_ids: (p0.id.clone(), p1.id.clone()),
        result: rule.result,
        result_id: res.id.clone(),
        chance: rule.chance,
        conds: rule.conds.clone(),
    })
}

/// 按目标作物 ID 查询可杂交出它的全部亲本路径。
pub fn crop_cross_paths_for(table: &CropTable, result_id: &str) -> Vec<CropCrossPath> {
    let Some(target) = table.index(result_id) else {
        return Vec::new();
    };
    table
        .mutations
        .rules
        .iter()
        .enumerate()
        .filter(|(_, rule)| rule.result == target)
        .filter_map(|(i, _)| build_cross_path(table, i))
        .collect()
}

/// 使用实际 [`MutationRule::missing`](mw_genome::MutationRule::missing) 判定
/// 某条杂交路径在当前场地尚缺哪些条件。
pub fn check_crop_cross_site(
    table: &CropTable,
    path: &CropCrossPath,
    site: &dyn SiteView,
) -> Vec<Missing> {
    table
        .mutations
        .rules
        .get(path.rule_index)
        .map(|rule| rule.missing(site))
        .unwrap_or_default()
}

/// 按作物 ID 查询图鉴条目。
pub fn crop_atlas_entry(table: &CropTable, crop_id: &str) -> Option<CropAtlasEntry> {
    let index = table.index(crop_id)?;
    let def = table.defs.get(index as usize)?;
    Some(CropAtlasEntry {
        index,
        id: def.id.clone(),
        produce: def.produce.clone(),
        window: def.window,
        substrate: def.substrate.clone(),
        stages: def.stages,
        stage_ms: def.stage_ms,
        rate_milli: def.rate_milli,
        cap_items: def.cap_items,
        cross_paths: crop_cross_paths_for(table, &def.id),
    })
}

/// 按产出物 ID 反查所有可产出该物品的作物图鉴条目。
pub fn crop_atlas_by_produce(table: &CropTable, produce_item: &str) -> Vec<CropAtlasEntry> {
    table
        .defs
        .iter()
        .filter(|def| def.produce == produce_item)
        .filter_map(|def| crop_atlas_entry(table, &def.id))
        .collect()
}

/// 列出作物表中的全部图鉴条目。
pub fn crop_atlas_all(table: &CropTable) -> Vec<CropAtlasEntry> {
    table
        .defs
        .iter()
        .filter_map(|def| crop_atlas_entry(table, &def.id))
        .collect()
}
