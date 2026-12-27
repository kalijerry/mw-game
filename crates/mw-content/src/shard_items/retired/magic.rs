//! 魔法线停用的键。

/// 魔法线里重复或没有规则可接的（#4894 #4890）：缓冲、水行、踏阶和缝纫台的改装件做的是同一件事；
/// 游戏没有负重上限，负重基料和药剂无处生效；六个采掘类工具模块和铭刻词条做的是同一件事
/// （连锁、耐久、丰采、自熔、原样、修补）。读场的勘测模块和感应护符同谐场读数牌重复，合并台同铭刻
/// 融合重复，研钵同磨坊重复；棒身不影响数值，不单做棒身和车床；同频背包同同频随身袋重复。
pub(super) const MAGIC: &[&str] = &[
    "module_cushion",
    "module_gill",
    "module_step",
    "brew_base_carry",
    "potion_carry",
    "module_fell",
    "module_save",
    "module_yield",
    "module_smelt",
    "module_precise",
    "module_mend",
    "module_survey",
    "charm_sensor",
    "merge_table",
    "mortar_pestle",
    "lathe_wand",
    "wand_shaft_wood",
    "bag_linked",
];
