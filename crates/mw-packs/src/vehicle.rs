//! 载具部件的内容声明：十一种部件和五种对接口、放置物品和配方，加上“整车”物品，随方块状态包装配。
//! 每种部件多重、起什么作用在 `mw-fleet`，靠方块名对上。

pub(crate) mod eras;
pub(crate) mod hull;

use mw_items::{Catalog, DataError};
use mw_world::{BlockDef, BlockRegistry, Registry, StateKind, TextureLayout};

/// 有正面的部件：放下时正面朝着玩家。朝向只管好不好看，出力方向由车头决定。
const FACED: [&str; 11] = [
    "base:vehicle_core",
    "base:vehicle_wheel",
    "base:vehicle_engine",
    "base:vehicle_motor",
    "base:vehicle_propeller",
    "base:vehicle_fin",
    "base:dock_out",
    "base:dock_in",
    "base:dock_power",
    "base:dock_fluid_out",
    "base:dock_fluid_in",
];

/// 空手右键有反应的部件：驾驶座能坐，对接口能打开看。
const USABLE: [&str; 7] = [
    "base:vehicle_core",
    "base:gun_ring_light",
    "base:gun_ring_heavy",
    "base:dock_out",
    "base:dock_in",
    "base:dock_fluid_out",
    "base:dock_fluid_in",
];

/// 四面一样的部件。
const PLAIN: [&str; 9] = [
    "base:gun_ring_light",
    "base:gun_ring_heavy",
    "base:gun_barrel",
    "base:gun_loader",
    "base:vehicle_rotor",
    "base:vehicle_wing",
    "base:vehicle_envelope",
    "base:vehicle_burner",
    "base:vehicle_gyro",
];

/// 全部载具部件在方块表里占多少个编号，有正面的每种四个朝向。
pub const IDS: usize = FACED.len() * 4 + PLAIN.len() + hull::HULLS.len();

/// 载具部件方块，追加到方块表末尾。已有同名方块时跳过。
pub fn register_blocks(registry: &mut Registry) -> Result<(), String> {
    let see_through = |def: &mut BlockDef| {
        def.opaque = def.name == "base:vehicle_envelope";
        def.usable = USABLE.contains(&&*def.name);
    };
    for name in FACED {
        if registry.lookup(name).is_none() {
            let mut def = registry.texture_slots().solid(name, TextureLayout::Faced)?;
            see_through(&mut def);
            registry.register_stateful(def, StateKind::Facing4)?;
        }
    }
    for name in PLAIN {
        if registry.lookup(name).is_none() {
            let mut def = registry.texture_slots().solid(name, TextureLayout::Cube)?;
            see_through(&mut def);
            registry.register(def)?;
        }
    }
    hull::register_blocks(registry)
}

/// 全部物品声明完以后的收尾：按在场的材料换配料、登记轻蒙皮。
pub fn finish_items(catalog: &mut Catalog) -> Result<(), DataError> {
    eras::finish(catalog)?;
    hull::finish(catalog)
}

/// 部件的放置物品与暂定配方（待平衡），只用基础材料。装了工业材料时，
/// 发动机这些由 [`eras`] 换成各自时代的料。
pub fn append_items(catalog: &mut Catalog) -> Result<(), DataError> {
    let items = r#"{"items": [
        {"key": "vehicle_core", "name": "载具核心", "category": "device", "max_stack": 16, "color": 11286066},
        {"key": "vehicle_wheel", "name": "车轮", "category": "device", "max_stack": 16, "color": 2763320},
        {"key": "vehicle_engine", "name": "载具发动机", "category": "device", "max_stack": 16, "color": 6121086},
        {"key": "vehicle_propeller", "name": "推进桨", "category": "device", "max_stack": 16, "color": 12159574},
        {"key": "vehicle_rotor", "name": "升力桨", "category": "device", "max_stack": 16, "color": 10120517},
        {"key": "vehicle_wing", "name": "机翼", "category": "device", "max_stack": 64, "color": 13489891},
        {"key": "vehicle_fin", "name": "舵", "category": "device", "max_stack": 64, "color": 13489891},
        {"key": "vehicle_envelope", "name": "气囊布", "category": "device", "max_stack": 64, "color": 11287090},
        {"key": "vehicle_burner", "name": "气囊加热器", "category": "device", "max_stack": 16, "color": 14715682},
        {"key": "vehicle_gyro", "name": "陀螺仪", "category": "device", "max_stack": 16, "color": 12085308},
        {"key": "dock_out", "name": "发货口", "category": "device", "max_stack": 16, "color": 14191146},
        {"key": "dock_in", "name": "收货口", "category": "device", "max_stack": 16, "color": 4886210},
        {"key": "vehicle_motor", "name": "载具电动机", "category": "device", "max_stack": 16, "color": 4163770},
        {"key": "dock_power", "name": "充电口", "category": "device", "max_stack": 16, "color": 15116854},
        {"key": "dock_fluid_out", "name": "供液口", "category": "device", "max_stack": 16, "color": 14191146},
        {"key": "dock_fluid_in", "name": "受液口", "category": "device", "max_stack": 16, "color": 4886210},
        {"key": "gun_ring_light", "name": "轻炮座圈", "category": "device", "max_stack": 16, "color": 6121086},
        {"key": "gun_ring_heavy", "name": "重炮座圈", "category": "device", "max_stack": 16, "color": 4010560},
        {"key": "gun_barrel", "name": "炮管", "category": "device", "max_stack": 64, "color": 5134440},
        {"key": "gun_loader", "name": "装填位", "category": "device", "max_stack": 16, "color": 12085308},
        {"key": "shell_light_ap", "name": "轻穿甲弹", "category": "device", "max_stack": 64, "color": 12607056},
        {"key": "shell_light_he", "name": "轻高爆弹", "category": "device", "max_stack": 64, "color": 14715682},
        {"key": "shell_heavy_ap", "name": "重穿甲弹", "category": "device", "max_stack": 16, "color": 9080726},
        {"key": "shell_heavy_he", "name": "重高爆弹", "category": "device", "max_stack": 16, "color": 11286066}]}"#;
    let recipes = r#"{"recipes": [
        {"id": "vehicle_core", "station": "workbench", "shape": ["C  ", "CGI", "PPP"],
         "key": {"C": "cloth_red", "G": "gear", "I": "iron_ingot", "P": "plank"},
         "output": {"item": "vehicle_core", "count": 1}},
        {"id": "vehicle_wheel", "station": "workbench", "shape": [" S ", "SIS", " S "],
         "key": {"S": "strap", "I": "iron_ingot"}, "output": {"item": "vehicle_wheel", "count": 2}},
        {"id": "vehicle_engine", "station": "workbench", "shape": ["IGI", "CFC", "III"],
         "key": {"I": "iron_ingot", "G": "gear", "C": "copper_ingot", "F": "furnace"},
         "output": {"item": "vehicle_engine", "count": 1}},
        {"id": "vehicle_propeller", "station": "workbench", "shape": [" P ", "PGP", " P "],
         "key": {"P": "plank", "G": "gear"}, "output": {"item": "vehicle_propeller", "count": 1}},
        {"id": "vehicle_rotor", "station": "workbench", "shape": ["PGP", " I "],
         "key": {"P": "plank", "G": "gear", "I": "iron_ingot"},
         "output": {"item": "vehicle_rotor", "count": 1}},
        {"id": "vehicle_wing", "station": "workbench", "shape": ["CCC", "SSS"],
         "key": {"C": "cloth_white", "S": "stick"}, "output": {"item": "vehicle_wing", "count": 6}},
        {"id": "vehicle_fin", "station": "workbench", "shape": ["CS", "CS", "CS"],
         "key": {"C": "cloth_white", "S": "stick"}, "output": {"item": "vehicle_fin", "count": 6}},
        {"id": "vehicle_wing_canvas", "station": "workbench", "shape": ["CCC", "SSS"],
         "key": {"C": "canvas", "S": "stick"}, "output": {"item": "vehicle_wing", "count": 12}},
        {"id": "vehicle_envelope", "station": "workbench", "shape": ["FCF", "CFC", "FCF"],
         "key": {"C": "cloth_white", "F": "fiber"}, "output": {"item": "vehicle_envelope", "count": 16}},
        {"id": "vehicle_burner", "station": "workbench", "shape": ["C C", "CFC", " I "],
         "key": {"C": "copper_ingot", "F": "campfire", "I": "iron_ingot"},
         "output": {"item": "vehicle_burner", "count": 1}},
        {"id": "vehicle_gyro", "station": "workbench", "shape": ["CGC", "GIG", "CGC"],
         "key": {"C": "copper_ingot", "G": "gear", "I": "iron_ingot"},
         "output": {"item": "vehicle_gyro", "count": 1}},
        {"id": "dock_out", "station": "workbench", "shape": ["III", "HCG", "III"],
         "key": {"I": "iron_ingot", "H": "hopper", "C": "chest", "G": "gear"},
         "output": {"item": "dock_out", "count": 1}},
        {"id": "dock_in", "station": "workbench", "shape": ["IHI", "ICI", "IGI"],
         "key": {"I": "iron_ingot", "H": "hopper", "C": "chest", "G": "gear"},
         "output": {"item": "dock_in", "count": 1}},
        {"id": "vehicle_motor", "station": "workbench", "shape": ["ICI", "CGC", "ICI"],
         "key": {"I": "iron_ingot", "C": "copper_ingot", "G": "gear"},
         "output": {"item": "vehicle_motor", "count": 1}},
        {"id": "dock_power", "station": "workbench", "shape": ["III", "CGC", "III"],
         "key": {"I": "iron_ingot", "C": "copper_ingot", "G": "gear"},
         "output": {"item": "dock_power", "count": 1}},
        {"id": "dock_fluid_out", "station": "workbench", "shape": ["III", "BLG", "III"],
         "key": {"I": "iron_ingot", "B": "bucket", "L": "glass", "G": "gear"},
         "output": {"item": "dock_fluid_out", "count": 1}},
        {"id": "dock_fluid_in", "station": "workbench", "shape": ["ILI", "IBI", "IGI"],
         "key": {"I": "iron_ingot", "B": "bucket", "L": "glass", "G": "gear"},
         "output": {"item": "dock_fluid_in", "count": 1}},
        {"id": "gun_ring_light", "station": "workbench", "shape": ["IGI", "I I", "III"],
         "key": {"I": "iron_ingot", "G": "gear"}, "output": {"item": "gun_ring_light", "count": 1}},
        {"id": "gun_ring_heavy", "station": "workbench", "shape": ["IGI", "GRG", "III"],
         "key": {"I": "iron_ingot", "G": "gear", "R": "gun_ring_light"},
         "output": {"item": "gun_ring_heavy", "count": 1}},
        {"id": "gun_barrel", "station": "workbench", "shape": ["III", "   ", "III"],
         "key": {"I": "iron_ingot"}, "output": {"item": "gun_barrel", "count": 2}},
        {"id": "gun_loader", "station": "workbench", "shape": ["I I", "IGI", "PPP"],
         "key": {"I": "iron_ingot", "G": "gear", "P": "plank"},
         "output": {"item": "gun_loader", "count": 1}},
        {"id": "shell_light_ap", "station": "workbench", "shape": [" I ", "ICI", " C "],
         "key": {"I": "iron_ingot", "C": "charcoal"}, "output": {"item": "shell_light_ap", "count": 4}},
        {"id": "shell_light_he", "station": "workbench", "shape": [" C ", "ICI", " C "],
         "key": {"I": "iron_ingot", "C": "charcoal"}, "output": {"item": "shell_light_he", "count": 4}},
        {"id": "shell_heavy_ap", "station": "workbench", "shape": ["III", "ICI", "CCC"],
         "key": {"I": "iron_ingot", "C": "charcoal"}, "output": {"item": "shell_heavy_ap", "count": 2}},
        {"id": "shell_heavy_he", "station": "workbench", "shape": ["ICI", "CCC", "ICI"],
         "key": {"I": "iron_ingot", "C": "charcoal"}, "output": {"item": "shell_heavy_he", "count": 2}}]}"#;
    catalog.append(items, recipes)?;
    catalog.append(KITS, r#"{"recipes": []}"#)
}

/// “整车”物品：右键空地放下就是能开的车，每种图纸一件。没有手工配方，由工厂产出。
const KITS: &str = include_str!("../data/vehicle_items.json");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_plan_has_its_kit() {
        let mut catalog = Catalog::default();
        catalog.append(KITS, r#"{"recipes": []}"#).unwrap();
        let (items, _) = catalog.build().unwrap();
        assert_eq!(items.len(), mw_vehicle_plan::PLANS.len());
        for id in mw_vehicle_plan::PLANS {
            let key = mw_vehicle_plan::item_of(id);
            assert!(items.id(&key).is_some(), "图纸 {id} 没有整车物品");
        }
    }
}
