//! 超重元素线的物品和纯固体工序（数量全部暂定，待平衡）。
//!
//! 重靶：贫铀溶成重元素盐，还原提纯，再按三种厚度溅射到靶托上。轻靶：聚变料灌进耐压安瓿。
//! 打出来的核素由热线抢时间加工（规则在 `mw-decay`），这里接它们的去处：稳定岛核素炼超重合金，
//! 长寿重核做衰变热电池，碎片回收铂族和铅，废靶重溶。带流体的工序在 `data/topics/superheavy.json`。

use serde_json::{json, Value};

use super::balance::{energy_for, station_balance, PROVISIONAL_PREFIX, STEP_MS};

/// 本专题新增的物品：键、中文名、颜色。
const ITEMS: [(&str, &str, u32); 16] = [
    ("heavy_salt", "重元素盐", 0x9A_A0_4C),
    ("heavy_feed_pure", "高纯靶材锭", 0x6A_70_66),
    ("target_backing", "靶托箔", 0xA8_AC_B8),
    ("heavy_target_thin", "重核薄靶", 0x7C_94_70),
    ("heavy_target_medium", "重核中靶", 0x64_80_58),
    ("heavy_target_thick", "重核厚靶", 0x4C_6A_42),
    ("heavy_target_spent", "打过的重靶", 0x5A_52_48),
    ("ampoule_shell", "耐压安瓿壳", 0xC0_D8_E0),
    ("light_ion_ampoule", "轻离子安瓿", 0x70_C8_E8),
    ("neutron_capsule", "中子源胶囊", 0xB8_E0_70),
    ("island_nuclide", "稳定岛核素", 0xF0_C0_50),
    ("long_heavy_nuclide", "长寿重核", 0xD0_80_50),
    ("nuclide_shards", "核碎片", 0x80_70_78),
    ("superheavy_alloy_ingot", "超重合金锭", 0x50_54_70),
    ("superheavy_plate", "超重屏蔽板", 0x48_50_78),
    ("superheavy_weight", "超重配重块", 0x3C_40_5C),
];

/// 一条固体工序。
struct Step {
    id: &'static str,
    station: &'static str,
    made: (&'static str, u32),
    needs: &'static [(&'static str, u32)],
    ms: u64,
}

const STEPS: [Step; 6] = [
    Step {
        id: "target_backing",
        station: "assembler",
        made: ("target_backing", 2),
        needs: &[("plate_tungsten", 1), ("wire_platinum", 1)],
        ms: 4000,
    },
    Step {
        id: "ampoule_shell",
        station: "assembler",
        made: ("ampoule_shell", 4),
        needs: &[("tube_titanium", 1), ("glass", 2)],
        ms: 4000,
    },
    Step {
        id: "superheavy_plate",
        station: "press",
        made: ("superheavy_plate", 1),
        needs: &[("superheavy_alloy_ingot", 1)],
        ms: 8000,
    },
    Step {
        id: "superheavy_weight",
        station: "lathe_t1",
        made: ("superheavy_weight", 1),
        needs: &[("superheavy_alloy_ingot", 1)],
        ms: 8000,
    },
    Step {
        id: "long_nuclide_pellet",
        station: "assembler",
        made: ("decay_pellet", 4),
        needs: &[("long_heavy_nuclide", 1), ("plate_titanium", 2)],
        ms: 8000,
    },
    // 比八块铱省料的一条，铱的那条保留。
    Step {
        id: "suit_shield_superheavy",
        station: "assembler",
        made: ("suit_shield_t3", 1),
        needs: &[("suit_shield_t2", 1), ("superheavy_plate", 1)],
        ms: 8000,
    },
];

/// 物品行，接在分片物品之后。
pub(super) fn item_rows() -> Vec<Value> {
    let row = |(key, name, color)| {
        json!({"key": key, "name": name, "category": "material",
               "max_stack": super::DEFAULT_STACK, "color": color})
    };
    ITEMS.map(row).into()
}

/// 固体工序的配方行；缺任何一种料或成品的那条不给。
pub(super) fn superheavy_recipes(exists: &impl Fn(&str) -> bool) -> Vec<Value> {
    let known = |s: &&Step| exists(s.made.0) && s.needs.iter().all(|n| exists(n.0));
    let row = |s: &Step| {
        // 装配机没有平衡表行，按工时计能耗（与组件配方一致）。
        let energy = match s.station {
            "assembler" => s.ms / STEP_MS,
            station => energy_for(station_balance(station)?, s.ms),
        };
        let needs = s.needs.iter();
        let needs: Vec<_> = needs.map(|(k, n)| json!({"item": k, "count": n})).collect();
        Some(
            json!({"id": format!("{PROVISIONAL_PREFIX}{}", s.id), "station": s.station,
            "output": {"item": s.made.0, "count": s.made.1}, "inputs": needs,
            "time_ms": s.ms, "energy": energy}),
        )
    };
    STEPS.iter().filter(known).filter_map(row).collect()
}
