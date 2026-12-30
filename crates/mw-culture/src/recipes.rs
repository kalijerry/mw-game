//! 培养罐菌种配方与全局参数的数据结构及校验装载。

use serde::Deserialize;
use std::collections::BTreeSet;

/// 单个菌种在培养罐中的配方定义。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Recipe {
    /// 单组输入物料标识与数量。
    pub inputs: Vec<(String, u32)>,
    /// 单组输出物料标识与按比例放大的基础速率。
    pub outputs: Vec<(String, u32)>,
    /// 可选的按温度吻合度比例消耗并返还剩余量的输入物料标识。
    pub partial: Option<String>,
    /// 培养罐单批基础耗时，单位为游戏毫秒。
    pub duration_ms: u64,
}
/// 单个菌种的最适温区与培养配方。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct StrainDef {
    /// 菌种唯一标识。
    pub id: String,
    /// 最适温区档位（`0..=4`）。
    pub optimal_temp: u8,
    /// 该菌种对应的培养配方。
    pub recipe: Recipe,
}
/// 培养罐与发酵缸共用的参数和菌种表。
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct VatRules {
    /// 可用菌种定义列表。
    pub strains: Vec<StrainDef>,
    /// 自动罐每组所需的菌群量。
    pub group_colony: u32,
    /// 自动罐菌群量上限。
    pub colony_cap: u32,
    /// 不调温时的基础功率，单位为瓦。
    pub base_power_w: u32,
    /// 每偏离环境温区一档增加的功率，单位为瓦。
    pub shift_power_w: u32,
    /// 手工发酵缸相对自动培养罐的时长倍数。
    pub hand_time_x: u64,
}

pub(crate) fn valid_amounts(items: &[(String, u32)], times: u32) -> bool {
    let mut names = BTreeSet::new();
    items.iter().all(|(id, n)| {
        !id.is_empty() && names.insert(id) && *n > 0 && n.checked_mul(times).is_some()
    })
}
impl VatRules {
    /// 从 JSON 解析培养罐规则，并校验菌群上限、温区范围与物料数量。
    pub fn from_json(s: &str) -> Result<Self, String> {
        let r: Self = serde_json::from_str(s).map_err(|e| e.to_string())?;
        if r.group_colony == 0
            || r.group_colony > r.colony_cap
            || r.hand_time_x == 0
            || r.strains.is_empty()
            || u64::from(r.base_power_w) + u64::from(r.shift_power_w) * 4 > u64::from(u32::MAX)
        {
            return Err("invalid vat parameters".into());
        }
        let max = r.colony_cap / r.group_colony;
        let mut ids = BTreeSet::new();
        for d in &r.strains {
            let p = &d.recipe;
            if d.id.is_empty()
                || !ids.insert(&d.id)
                || d.optimal_temp > 4
                || p.duration_ms == 0
                || p.duration_ms.checked_mul(r.hand_time_x).is_none()
                || p.inputs.is_empty()
                || p.outputs.is_empty()
                || !valid_amounts(&p.inputs, max)
                || !valid_amounts(&p.outputs, max)
                || p.partial
                    .as_ref()
                    .is_some_and(|id| !p.inputs.iter().any(|(key, _)| key == id))
            {
                return Err(format!("invalid strain '{}'", d.id));
            }
        }
        Ok(r)
    }
}
