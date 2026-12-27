//! 青铜时代的三种青铜、炼铅和磨光石材（数量与工时暂定）。
//!
//! 坩埚炉不耗电、漏斗能喂料接成品。三种青铜各有长处：锡青铜硬，做工具；铅青铜好铸，
//! 在坩埚里直接铸齿轮，出得多；砷铜好锻，上铁砧打板，出得多。
//! 雄黄从铜矿石里筛拣出来。磨坊也能磨铜铁矿石：四块出五份粉，粮食和矿共用一台。

use super::early::{made, Made};

const CRUCIBLE: &str = "crucible_furnace";
// 磨光走磨坊：砂轮的右键是手摇研磨，不能当工场机器用。
const MILL: &str = super::GRAIN_MILL_STATION;

/// 本文件的工位配方。
pub(super) fn station_rows() -> Vec<Made> {
    let mut rows = vec![
        made(
            "smelt_lead",
            CRUCIBLE,
            &[("ore_lead", 2), ("charcoal", 1)],
            ("ingot_lead", 2),
            10_000,
        ),
        made(
            "tin_bronze",
            CRUCIBLE,
            &[("copper_ingot", 3), ("ingot_tin", 1)],
            ("ingot_bronze", 4),
            10_000,
        ),
        made(
            "leaded_bronze",
            CRUCIBLE,
            &[("copper_ingot", 3), ("ingot_lead", 1)],
            ("ingot_leaded_bronze", 4),
            8_000,
        ),
        made(
            "arsenic_copper",
            CRUCIBLE,
            &[("copper_ingot", 4), ("realgar", 1)],
            ("ingot_arsenic_copper", 4),
            10_000,
        ),
        made(
            "cast_gear",
            CRUCIBLE,
            &[("ingot_leaded_bronze", 2)],
            ("gear_bronze", 3),
            8_000,
        ),
        made(
            "forge_arsenic",
            "anvil",
            &[("ingot_arsenic_copper", 2)],
            ("plate_bronze", 3),
            8_000,
        ),
        made(
            "polish_stone",
            MILL,
            &[("stone", 1)],
            ("polished_stone", 1),
            3_000,
        ),
        made(
            "polish_limestone",
            MILL,
            &[("limestone", 1)],
            ("polished_limestone", 1),
            3_000,
        ),
    ];
    for (tag, ore, dust) in [
        ("mill_copper_ore", "copper_ore", "copper_dust"),
        ("mill_iron_ore", "iron_ore", "iron_dust"),
    ] {
        rows.push(made(tag, MILL, &[(ore, 4)], (dust, 5), 8_000));
    }
    let mut pick = made(
        "pick_realgar",
        "sieve",
        &[("copper_ore", 4)],
        ("copper_dust", 4),
        6_000,
    );
    pick.side = Some(("realgar", 1));
    rows.push(pick);
    rows
}
