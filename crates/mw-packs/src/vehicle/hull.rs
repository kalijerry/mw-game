//! 轻蒙皮方块：铝、钛和复合材料。拼在载具上比钢铁方块轻得多，多重多耐撞在 `mw-fleet`，靠方块名对上。
//! 物品和配方只在材料登记了的整合里出现。

use mw_items::{Catalog, DataError};
use mw_world::{BlockRegistry, Registry, TextureLayout};

/// 方块名（不带前缀）、中文名、图标色、工作台摆法和它用的料。
struct Hull {
    key: &'static str,
    name: &'static str,
    color: u32,
    shape: [&'static str; 3],
    uses: [(&'static str, &'static str); 2],
}

/// 一次出几格。
const BATCH: u32 = 8;

pub(super) const HULLS: [&str; 3] = [
    "base:vehicle_hull_aluminum",
    "base:vehicle_hull_titanium",
    "base:vehicle_hull_composite",
];

const RECIPES: [Hull; 3] = [
    Hull {
        key: "vehicle_hull_aluminum",
        name: "铝蒙皮",
        color: 0xc3_c9_cf,
        shape: ["ARA", "R R", "ARA"],
        uses: [("A", "plate_aluminum"), ("R", "rod_aluminum")],
    },
    Hull {
        key: "vehicle_hull_titanium",
        name: "钛蒙皮",
        color: 0x8d_93_a0,
        shape: ["ARA", "R R", "ARA"],
        uses: [("A", "plate_titanium"), ("R", "rod_titanium")],
    },
    Hull {
        key: "vehicle_hull_composite",
        name: "复合材料蒙皮",
        color: 0x33_3a_46,
        shape: ["ARA", "R R", "ARA"],
        uses: [("A", "composite_panel"), ("R", "composite_beam")],
    },
];

pub(super) fn register_blocks(registry: &mut Registry) -> Result<(), String> {
    for name in HULLS {
        if registry.lookup(name).is_none() {
            let def = registry.texture_slots().solid(name, TextureLayout::Cube)?;
            registry.register(def)?;
        }
    }
    Ok(())
}

/// 全部物品都声明完以后调用：材料在场的那几种才登记。
pub(crate) fn finish(catalog: &mut Catalog) -> Result<(), DataError> {
    for h in &RECIPES {
        if !h.uses.iter().all(|(_, item)| catalog.has_item(item)) || catalog.has_item(h.key) {
            continue;
        }
        let key: Vec<String> = h
            .uses
            .iter()
            .map(|(k, item)| format!(r#""{k}": "{item}""#))
            .collect();
        let shape: Vec<String> = h.shape.iter().map(|row| format!(r#""{row}""#)).collect();
        let items = format!(
            r#"{{"items": [{{"key": "{}", "name": "{}", "category": "block", "max_stack": 64, "color": {}}}]}}"#,
            h.key, h.name, h.color
        );
        let recipes = format!(
            r#"{{"recipes": [{{"id": "{0}", "station": "workbench", "shape": [{1}], "key": {{{2}}}, "output": {{"item": "{0}", "count": {BATCH}}}}}]}}"#,
            h.key,
            shape.join(", "),
            key.join(", "),
        );
        catalog.append(&items, &recipes)?;
    }
    Ok(())
}
