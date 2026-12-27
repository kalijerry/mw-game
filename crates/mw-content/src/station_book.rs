//! 从内置机器数据整理出配方查询要用的资料：各配方站的机器等级与流体配方。

use mw_items::{FluidRecipe, StationBook};

use crate::content_shell::{
    ACID_CHEM_JSON, COKE_CHEM_JSON, COLD_CHEM_JSON, EXTRACTION_CHEM_JSON, OPTICS_CHEM_JSON,
    PARK_JSON, RF_CHEM_JSON, SERVER_CHEM_JSON, SHELL_CHEM_JSON, STEAM_WATER_JSON,
};
use crate::data::{FluidRecipeDef, Tier1};
use crate::{CHEM1_JSON, POWER_SHARD_JSON, SHELL_JSON, TIER1_JSON};

/// 内置数据随程序编译，解析失败说明数据本身坏了，由返回值告知调用方。
pub fn station_book() -> Result<StationBook, serde_json::Error> {
    let mut book = StationBook::default();
    for text in [
        TIER1_JSON,
        CHEM1_JSON,
        SHELL_JSON,
        SHELL_CHEM_JSON,
        ACID_CHEM_JSON,
        COKE_CHEM_JSON,
        crate::content_shell::TIMBER_CHEM_JSON,
        crate::shard_items::seawater_recipes::json(),
        OPTICS_CHEM_JSON,
        SERVER_CHEM_JSON,
        COLD_CHEM_JSON,
        EXTRACTION_CHEM_JSON,
        STEAM_WATER_JSON,
        crate::content_shell::BUCKET_CHEM_JSON,
        RF_CHEM_JSON,
        crate::content_shell::SMART_JSON,
        PARK_JSON,
        POWER_SHARD_JSON,
        crate::content_shell::VAULT_MACHINES_JSON,
    ] {
        let d: Tier1 = serde_json::from_str(text)?;
        for m in &d.machines {
            book.add_station(&m.station, m.tier);
            let item = m.block.strip_prefix("base:").unwrap_or(&m.block);
            book.add_worker(&m.station, m.tier, item);
            for extra in &m.also {
                book.add_station(extra, m.tier);
                book.add_worker(extra, m.tier, item);
            }
        }
        d.fluid_recipes.into_iter().for_each(|r| add(&mut book, r));
    }
    for m in crate::chem_extra::extra_machines()? {
        book.add_station(&m.station, m.tier);
        let item = m.block.strip_prefix("base:").unwrap_or(&m.block);
        book.add_worker(&m.station, m.tier, item);
    }
    for r in crate::chem_extra::extra_recipes()? {
        add(&mut book, r);
    }
    Ok(book)
}

fn add(book: &mut StationBook, r: FluidRecipeDef) {
    book.add_fluid(FluidRecipe {
        station: r.station,
        min_tier: r.min_tier,
        fluids_in: r.inputs,
        fluids_out: r.outputs,
        items_in: r.items,
        items_out: r.item_outputs,
        time_ms: r.time_ms,
        energy: r.energy,
    });
}

#[cfg(test)]
mod tests {
    #[test]
    fn builtin_data_yields_tiers_and_fluid_recipes() {
        let book = super::station_book().expect("内置数据应能解析");
        assert_eq!(book.tier("crusher"), Some(1));
        assert!(!book.fluids().is_empty());
    }

    #[test]
    fn a_recipe_keeps_the_tier_it_asks_for() {
        let book = super::station_book().expect("内置数据应能解析");
        let leach =
            |f: &&mw_items::FluidRecipe| f.items_out.iter().any(|(k, _)| k == "tungsten_oxide");
        let found = book.fluids().iter().find(leach).expect("应有钨的浸出配方");
        assert_eq!(found.min_tier, 5);
        assert_eq!(book.tier(&found.station), Some(2));
        assert_eq!(book.worker(found), Some("chem_controller_t5"));
    }
}
