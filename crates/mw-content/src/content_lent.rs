//! 化工表借设备：每张数据表单独装配，表里的设备只认本表的流体配方。
//!
//! 化工表的配方写在混合机、分馏塔、离心机这些配方站上，而这些设备登记在别的表里。
//! 不借过来，配方不会报错，只会装不到任何机器上。借来的设备只添流体配方，物品配方仍由原表给。

use crate::data::{MachineDef, Tier1};
use crate::{CHEM1_JSON, SHELL_JSON};

/// `d` 里有流体配方、却没有设备的配方站，到一档化工表和机器壳表里借齐该站的全部设备。
pub(crate) fn lent_machines(d: &Tier1) -> Result<Vec<MachineDef>, serde_json::Error> {
    let mut out: Vec<MachineDef> = Vec::new();
    for text in [CHEM1_JSON, SHELL_JSON] {
        let other: Tier1 = serde_json::from_str(text)?;
        out.extend(other.machines.into_iter().filter(|m| {
            // 并行控制器顶的工位（`also`）有流体配方，控制器也要借。
            (d.fluid_recipes.iter()).any(|r| r.station == m.station || m.also.contains(&r.station))
                && !d.machines.iter().any(|own| own.station == m.station)
        }));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::lent_machines;
    use crate::content_shell::{
        ACID_CHEM_JSON, COKE_CHEM_JSON, COLD_CHEM_JSON, PARK_JSON, STEAM_WATER_JSON,
    };
    use crate::data::Tier1;
    use crate::{CHEM1_JSON, POWER_SHARD_JSON, SHELL_JSON, TIER1_JSON};

    fn parse(text: &str) -> Tier1 {
        serde_json::from_str(text).unwrap()
    }

    /// 和装配时一样分组。
    fn tables() -> Vec<(&'static str, Tier1)> {
        let mut chem = crate::chem_extra::shell_chem_def().unwrap();
        chem.fluid_recipes
            .extend(parse(ACID_CHEM_JSON).fluid_recipes);
        let coke = parse(COKE_CHEM_JSON);
        chem.machines.extend(coke.machines);
        chem.fluid_recipes.extend(coke.fluid_recipes);
        let cold = parse(COLD_CHEM_JSON);
        chem.machines.extend(cold.machines);
        chem.fluid_recipes.extend(cold.fluid_recipes);
        let timber = parse(crate::content_shell::TIMBER_CHEM_JSON);
        chem.machines.extend(timber.machines);
        chem.fluid_recipes.extend(timber.fluid_recipes);
        let sea = parse(crate::shard_items::seawater_recipes::json());
        chem.machines.extend(sea.machines);
        chem.fluid_recipes.extend(sea.fluid_recipes);
        let water = parse(STEAM_WATER_JSON);
        chem.machines.extend(water.machines);
        chem.fluid_recipes.extend(water.fluid_recipes);
        let park = parse(PARK_JSON);
        chem.machines.extend(park.machines);
        chem.fluid_recipes.extend(park.fluid_recipes);
        let lent = lent_machines(&chem).unwrap();
        chem.machines.extend(lent);
        vec![
            ("tier1", parse(TIER1_JSON)),
            ("chem1", parse(CHEM1_JSON)),
            ("shell_machines", parse(SHELL_JSON)),
            ("shell_chem", chem),
            ("power_shard", parse(POWER_SHARD_JSON)),
        ]
    }

    /// 写错配方站的配方在游戏里只会悄悄消失，这里直接点名。
    #[test]
    fn every_fluid_recipe_has_a_machine() {
        let mut lost = Vec::new();
        for (name, d) in tables() {
            for r in &d.fluid_recipes {
                let fits =
                    |m: &crate::data::MachineDef| m.station == r.station && m.tier >= r.min_tier;
                if !d.machines.iter().any(fits) {
                    lost.push(format!("{name}: {} @ {}", r.key, r.station));
                }
            }
        }
        assert!(lost.is_empty(), "装不上任何设备：{lost:#?}");
    }

    /// 一级机器登记在 `tier1.json`，化工表借不到它：写给这种工位的流体配方，一级机器开不了工，
    /// 高档的却能做，很难发现。这类工序要写成单机配方。
    #[test]
    fn no_fluid_recipe_skips_the_first_tier_machine() {
        let first = parse(TIER1_JSON);
        let mut lost = Vec::new();
        for (name, d) in tables() {
            for r in d.fluid_recipes.iter().filter(|r| r.min_tier <= 1) {
                let serves = |m: &&crate::data::MachineDef| m.station == r.station;
                if let Some(m) = first.machines.iter().find(serves) {
                    if !d.machines.iter().any(|own| own.block == m.block) {
                        lost.push(format!("{name}: {} @ {}", r.key, r.station));
                    }
                }
            }
        }
        assert!(lost.is_empty(), "一级机器开不了工：{lost:#?}");
    }
}
