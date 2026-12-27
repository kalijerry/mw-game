//! 机器壳的行为映射：读入 `data/shell_machines.json`，方块表里没有的壳跳过。

use crate::content::{Content, ContentError};
use crate::content_cooler::COOLER_STATION;
use crate::data::Tier1;
use crate::shard_items::{
    comb_byproducts, electric_byproducts, era_byproducts, farm_byproducts, mix_byproducts,
    ore_byproducts, ore_grade_byproducts, ore_route_byproducts, recycle_byproducts,
    sample_byproducts, textile_byproducts,
};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_world::BlockRegistry;

/// 机器壳的化工行为映射。
pub const SHELL_CHEM_JSON: &str = include_str!("../data/shell_chem.json");

/// 工业桶的灌装与卸料。
pub(crate) const BUCKET_CHEM_JSON: &str = include_str!("../data/bucket_chem.json");

/// 酸、碱、氨与硝酸的配方，都在化工控制器上做，并入化工行为映射。
pub const ACID_CHEM_JSON: &str = include_str!("../data/acid_chem.json");

/// 焦化、耐火材料和蒸汽炼钢的设备与配方。
pub const COKE_CHEM_JSON: &str = include_str!("../data/coke_chem.json");
/// 木材深加工的设备与工序。
pub const TIMBER_CHEM_JSON: &str = include_str!("../data/timber_chem.json");
/// 冷却水与制冷的机器和工序。
pub const COLD_CHEM_JSON: &str = include_str!("../data/cold_chem.json");
/// 多级萃取线。
pub const EXTRACTION_CHEM_JSON: &str = include_str!("../data/extraction_chem.json");
/// 化合物半导体与射频的机器和工序。
pub const RF_CHEM_JSON: &str = include_str!("../data/rf_chem.json");

/// 园区公用工程的设备和工序。
pub(crate) const PARK_JSON: &str = include_str!("../data/park.json");
/// 服务器部件的机器和工序。
pub const SERVER_CHEM_JSON: &str = include_str!("../data/server_chem.json");
/// 光学与激光的设备与配方。
pub const OPTICS_CHEM_JSON: &str = include_str!("../data/optics_chem.json");
/// 蒸汽时代软水、高压汽和烘干的设备与配方。
pub const STEAM_WATER_JSON: &str = include_str!("../data/steam_water.json");
/// 铁路货运车站的进出货口。
const RAIL_JSON: &str = include_str!("../data/shell_rail.json");
pub(crate) const SMART_JSON: &str = include_str!("../data/smart.json");

/// 机器壳的行为映射：高档加工机、储能与光伏，以及 0 至 7 档电缆。数值为暂定值。
pub const SHELL_JSON: &str = include_str!("../data/shell_machines.json");

/// 库网的加工机。方块由库网登记，没装库网的宿主里没有它们，所以不算进跳过名单。
pub(crate) const VAULT_MACHINES_JSON: &str = include_str!("../data/vault_machines.json");

/// 行为映射里有自己窗口的方块名：加工机、储能与发电机，不含电缆。
pub fn shell_window_blocks() -> Result<Vec<String>, ContentError> {
    let d: Tier1 = serde_json::from_str(SHELL_JSON).map_err(|e| ContentError(e.to_string()))?;
    let vault: Tier1 =
        serde_json::from_str(VAULT_MACHINES_JSON).map_err(|e| ContentError(e.to_string()))?;
    let machines = d
        .machines
        .into_iter()
        .chain(vault.machines)
        .map(|m| m.block);
    let storages = d.storages.into_iter().map(|s| s.block);
    let generators = d.generators.into_iter().map(|g| g.block);
    Ok(machines.chain(storages).chain(generators).collect())
}

impl Content {
    /// 机器壳的行为映射。方块表里没有的方块（例如只装了旧方块的宿主）跳过，
    /// 跳过的方块名可由 [`Self::skipped_blocks`] 查到。与 [`Self::load`] 并用。
    pub fn load_shell(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let mut d: Tier1 =
            serde_json::from_str(SHELL_JSON).map_err(|e| ContentError(e.to_string()))?;
        let smart: Tier1 =
            serde_json::from_str(SMART_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.fluid_recipes.extend(
            smart
                .fluid_recipes
                .into_iter()
                .filter(|r| r.station == "assembler"),
        );
        let mut skipped = Vec::new();
        let mut keep = |name: &str| {
            let known = blocks.lookup(name).is_some();
            if !known {
                skipped.push(name.to_owned());
            }
            known
        };
        d.cables.retain(|c| keep(&c.block));
        d.generators.retain(|c| keep(&c.block));
        d.storages.retain(|c| keep(&c.block));
        d.machines.retain(|c| keep(&c.block));
        let vault: Tier1 =
            serde_json::from_str(VAULT_MACHINES_JSON).map_err(|e| ContentError(e.to_string()))?;
        let known = |m: &crate::data::MachineDef| blocks.lookup(&m.block).is_some();
        d.machines.extend(vault.machines.into_iter().filter(known));
        let coolers: Vec<_> = d
            .machines
            .iter()
            .filter(|m| m.station == COOLER_STATION)
            .filter_map(|m| Some((blocks.lookup(&m.block)?, m.tier)))
            .collect();
        let mut out = Self::from_def(
            d,
            items,
            recipes,
            blocks,
            crate::content::SHELL_MACHINE_FLUID_RECIPE_BASE,
        )?;
        out.add_coolers(items, &coolers)?;
        out.skipped = skipped;
        out.add_byproducts(items, recipes, &ore_byproducts())?;
        out.add_byproducts(items, recipes, &ore_grade_byproducts())?;
        out.add_byproducts(items, recipes, &ore_route_byproducts())?;
        out.add_byproducts(
            items,
            recipes,
            &recycle_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &mix_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &comb_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &farm_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &textile_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &era_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &electric_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        out.add_byproducts(
            items,
            recipes,
            &sample_byproducts(&|k: &str| items.id(k).is_some()),
        )?;
        Ok(out)
    }

    /// 机器壳的化工行为映射：化工控制器的裂解与分馏塔控制器按层数收集。
    /// 流体编号与一档化工内容共用，配方编号接在其后；与 [`Self::load_shell`] 并用。
    pub fn load_shell_chem(
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        blocks: &dyn BlockRegistry,
    ) -> Result<Self, ContentError> {
        let mut d = crate::chem_extra::shell_chem_def().map_err(|e| ContentError(e.to_string()))?;
        let acid: Tier1 =
            serde_json::from_str(ACID_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.fluid_recipes.extend(acid.fluid_recipes);
        let coke: Tier1 =
            serde_json::from_str(COKE_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(coke.machines);
        d.fluid_recipes.extend(coke.fluid_recipes);
        let server: Tier1 =
            serde_json::from_str(SERVER_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(server.machines);
        d.fluid_recipes.extend(server.fluid_recipes);
        let optics: Tier1 =
            serde_json::from_str(OPTICS_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(optics.machines);
        d.fluid_recipes.extend(optics.fluid_recipes);
        let cold: Tier1 =
            serde_json::from_str(COLD_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(cold.machines);
        d.fluid_recipes.extend(cold.fluid_recipes);
        let water: Tier1 =
            serde_json::from_str(STEAM_WATER_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(water.machines);
        d.fluid_recipes.extend(water.fluid_recipes);
        let timber: Tier1 =
            serde_json::from_str(TIMBER_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(timber.machines);
        d.fluid_recipes.extend(timber.fluid_recipes);
        let extraction: Tier1 =
            serde_json::from_str(EXTRACTION_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(extraction.machines);
        d.fluid_recipes.extend(extraction.fluid_recipes);
        let sea: Tier1 = serde_json::from_str(crate::shard_items::seawater_recipes::json())
            .map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(sea.machines);
        d.fluid_recipes.extend(sea.fluid_recipes);
        // 追加到旧工序之后，保留既有流体配方编号。
        let buckets: Tier1 =
            serde_json::from_str(BUCKET_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.fluid_recipes.extend(buckets.fluid_recipes);
        let park: Tier1 =
            serde_json::from_str(PARK_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(park.machines);
        d.fluid_recipes.extend(park.fluid_recipes);
        let rf: Tier1 =
            serde_json::from_str(RF_CHEM_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(rf.machines);
        d.fluid_recipes.extend(rf.fluid_recipes);
        let lent =
            crate::content_lent::lent_machines(&d).map_err(|e| ContentError(e.to_string()))?;
        let borrowed: Vec<_> = lent.iter().map(|m| m.block.clone()).collect();
        d.machines.extend(lent);
        let rail: Tier1 =
            serde_json::from_str(RAIL_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.machines.extend(rail.machines);
        let smart: Tier1 =
            serde_json::from_str(SMART_JSON).map_err(|e| ContentError(e.to_string()))?;
        d.fluid_recipes.extend(
            smart
                .fluid_recipes
                .into_iter()
                .filter(|r| r.station != "assembler"),
        );
        let mut skipped = Vec::new();
        d.machines.retain(|m| {
            let known = blocks.lookup(&m.block).is_some();
            if !known {
                skipped.push(m.block.clone());
            }
            known
        });
        // 挂具线的槽和部件同样只接方块表里有的。
        d.baths.retain(|b| blocks.lookup(&b.block).is_some());
        d.bath_parts.retain(|p| blocks.lookup(&p.block).is_some());
        let mut out = Self::from_def(
            d,
            items,
            recipes,
            blocks,
            crate::content::SHELL_FLUID_RECIPE_BASE,
        )?;
        // 借来的设备在原表里已经有物品配方，这里只添流体配方。
        for name in borrowed {
            if let Some(list) = blocks.lookup(&name).and_then(|b| out.recipes.get_mut(&b)) {
                list.retain(|r| r.id >= crate::content::SHELL_FLUID_RECIPE_BASE);
            }
        }
        out.skipped = skipped;
        Ok(out)
    }

    /// Adds a second output to machine recipes: `(recipe id, item key, count)`.
    /// Item recipes have one output, so by-products such as tailings and slag are
    /// attached here. Recipes missing from the registry are skipped.
    fn add_byproducts(
        &mut self,
        items: &ItemRegistry,
        recipes: &RecipeRegistry,
        extra: &[(String, String, u32)],
    ) -> Result<(), ContentError> {
        for (rid, key, n) in extra {
            let Some(index) = recipes.all().iter().position(|r| &r.id == rid) else {
                continue;
            };
            let item = items
                .id(key)
                .ok_or_else(|| ContentError(format!("unknown item {key}")))?
                .0;
            for list in self.recipes.values_mut() {
                for r in list.iter_mut().filter(|r| r.id == index as u32) {
                    r.outputs.push((item, *n));
                }
            }
        }
        Ok(())
    }

    /// [`Self::load_shell`] 因方块表缺少而跳过的方块名。
    pub fn skipped_blocks(&self) -> &[String] {
        &self.skipped
    }
}
