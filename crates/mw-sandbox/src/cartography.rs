//! 制图台、物品展示框、磁石与 8 色旗帜方块定义，以及制图台与探索仪表的共享规则常量。
//!
//! 全部方块追加在既有方块表之后，不扰动任何历史编号；纯底座零玩法包即可完整使用。

use mw_world::{BlockId, BlockRegistry, HarvestReq, Registry, StateKind, TextureLayout, ToolKind};

/// 制图台方块名。
pub const CARTOGRAPHY_TABLE: &str = "base:cartography_table";
/// 物品展示框方块名（4 向朝向族）。
pub const ITEM_FRAME: &str = "base:item_frame";
/// 磁石方块名（右键指南针绑定目标位置）。
pub const LODESTONE: &str = "base:lodestone";

/// 物品标识常量，供单机、服务端与界面共用。
pub const ITEM_PAPER: &str = "paper";
/// 空白地图物品标识。
pub const ITEM_EMPTY_MAP: &str = "empty_map";
/// 编号地图物品标识。
pub const ITEM_FILLED_MAP: &str = "filled_map";
/// 指南针物品标识。
pub const ITEM_COMPASS: &str = "compass";
/// 追溯指南针物品标识。
pub const ITEM_RECOVERY_COMPASS: &str = "recovery_compass";
/// 时钟物品标识。
pub const ITEM_CLOCK: &str = "clock";
/// 望远镜物品标识。
pub const ITEM_SPYGLASS: &str = "spyglass";
/// 锁定地图用的玻璃板物品标识。
pub const ITEM_GLASS_PANE: &str = "glass_pane";

/// 8 色旗帜方块定义：`(方块名, 显示名, RGB 颜色)`。
pub const BANNERS: [(&str, &str, [u8; 3]); 8] = [
    ("base:banner_white", "白色旗帜", [242, 242, 242]),
    ("base:banner_black", "黑色旗帜", [42, 42, 46]),
    ("base:banner_red", "红色旗帜", [202, 62, 68]),
    ("base:banner_orange", "橙色旗帜", [225, 130, 48]),
    ("base:banner_yellow", "黄色旗帜", [236, 208, 70]),
    ("base:banner_green", "绿色旗帜", [73, 178, 82]),
    ("base:banner_blue", "蓝色旗帜", [60, 126, 206]),
    ("base:banner_violet", "紫色旗帜", [138, 76, 168]),
];

/// 制图台支持的三类操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CartographyOp {
    /// 消耗一张纸，将未锁定地图放大一档比例（1:1 → … → 1:16）。
    ScaleUp,
    /// 消耗一张空白地图，复制一份共享同一编号（动态同步更新）的地图分身。
    Clone,
    /// 消耗一块玻璃板，生成永久冻结的锁定地图副本。
    Lock,
}

impl CartographyOp {
    /// 解析网络意图动词。
    pub fn from_verb(verb: &str) -> Option<Self> {
        match verb {
            "scale" => Some(Self::ScaleUp),
            "clone" => Some(Self::Clone),
            "lock" => Some(Self::Lock),
            _ => None,
        }
    }

    /// 对应的网络意图动词。
    pub const fn as_verb(self) -> &'static str {
        match self {
            Self::ScaleUp => "scale",
            Self::Clone => "clone",
            Self::Lock => "lock",
        }
    }

    /// 所需辅助材料物品标识。
    pub const fn material_key(self) -> &'static str {
        match self {
            Self::ScaleUp => ITEM_PAPER,
            Self::Clone => ITEM_EMPTY_MAP,
            Self::Lock => ITEM_GLASS_PANE,
        }
    }
}

/// 判断方块名是否为制图台。
pub fn is_cartography_table(name: &str) -> bool {
    name == CARTOGRAPHY_TABLE
}

/// 判断方块名是否为磁石。
pub fn is_lodestone(name: &str) -> bool {
    name == LODESTONE
}

/// 判断方块名是否为物品展示框（含任意朝向变体）。
pub fn is_item_frame(name: &str) -> bool {
    name == ITEM_FRAME || name.starts_with("base:item_frame:")
}

/// 若方块是旗帜，返回其地图地标颜色与显示名。
pub fn banner_info(name: &str) -> Option<([u8; 3], &'static str)> {
    BANNERS
        .iter()
        .find(|(b, _, _)| *b == name)
        .map(|(_, label, color)| (*color, *label))
}

/// 按固定顺序在方块表末尾登记制图台、物品展示框、磁石与 8 色旗帜，返回新增编号。
pub fn register_cartography_blocks(reg: &mut Registry) -> Result<Vec<BlockId>, String> {
    let mut slots = reg.texture_slots();
    let mut ids = Vec::new();
    if reg.lookup(CARTOGRAPHY_TABLE).is_none() {
        let mut def = slots.solid(CARTOGRAPHY_TABLE, TextureLayout::Capped)?;
        def.usable = true;
        def.break_ms = 900;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Axe,
            min_tier: 0,
        });
        ids.push(reg.register(def)?);
    }
    if reg.lookup(ITEM_FRAME).is_none() {
        let mut def = slots.solid(ITEM_FRAME, TextureLayout::Cube)?;
        def.solid = false;
        def.opaque = false;
        def.usable = true;
        def.needs_support = true;
        def.break_ms = 400;
        let first = reg.register_stateful(def, StateKind::Facing4)?;
        ids.extend((0..StateKind::Facing4.variants()).map(|i| BlockId(first.0 + u32::from(i))));
    }
    if reg.lookup(LODESTONE).is_none() {
        let mut def = slots.solid(LODESTONE, TextureLayout::Capped)?;
        def.usable = true;
        def.break_ms = 2_000;
        def.harvest = Some(HarvestReq {
            kind: ToolKind::Pickaxe,
            min_tier: 1,
        });
        ids.push(reg.register(def)?);
    }
    for (name, _, _) in BANNERS {
        if reg.lookup(name).is_some() {
            continue;
        }
        let mut def = slots.solid(name, TextureLayout::Cube)?;
        def.solid = false;
        def.opaque = false;
        def.usable = true;
        def.break_ms = 500;
        ids.push(reg.register(def)?);
    }
    Ok(ids)
}
