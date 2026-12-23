//! 扩展矿石、外域矿根、碎石带矿团与可选地表征兆方块的统一索引表。
//!
//! 全部槽位默认均为 `Option<BlockId>`，`v1` 调色板注册时保持 `None`，
//! 不改变既有 `v1` 方块编号；扩展宿主通过 [`ExtendedOres::from_registry`] 无恐慌绑定，
//! 或显式调用 [`ExtendedOres::register_missing`] 在注册表末尾追加。

use crate::palette::{BlockId, Palette};
use mw_world::{BlockDef, BlockRegistry, Registry, UNBREAKABLE};

/// 扩展本土与外域矿石短名（不含 `base:` 与 `ore_` 前缀）。
pub const EXTENDED_ORE_NAMES: [&str; 9] = [
    "gold", "lead", "silver", "bauxite", "chromium", "uranium", "titanium", "tungsten", "iridium",
];

/// 碎石带矿团稳定主键（与决策 0014 D5 及 `mw-mod-worldext` 一致）。
pub const CLUMP_ORE_NAMES: [&str; 4] = ["clump_ore_a", "clump_ore_b", "clump_ore_c", "clump_ore_d"];

/// 扩展与外域露头短名（不含 `base:` 与 `outcrop_` 前缀）。
pub const EXTENDED_OUTCROP_NAMES: [&str; 6] = [
    "bauxite", "chromium", "uranium", "titanium", "tungsten", "iridium",
];

/// 扩展矿石与可选地表征兆方块的可空编号表。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExtendedOres {
    /// 扩展矿石：`gold, lead, silver, bauxite, chromium, uranium, titanium, tungsten, iridium`。
    pub ores: [Option<BlockId>; 9],
    /// 浮礁/扩展矿根 11（`base:ore_root_11`）。
    pub ore_root_11: Option<BlockId>,
    /// 碎石带矿团甲至丁（`base:clump_ore_{a,b,c,d}`）。
    pub clump_ore: [Option<BlockId>; 4],
    /// 扩展与外域露头：`bauxite, chromium, uranium, titanium, tungsten, iridium`。
    pub outcrops: [Option<BlockId>; 6],
    /// 可选地表铁帽/蚀变征兆岩（`base:gossan_rock`），缺失时安全回退。
    pub gossan_rock: Option<BlockId>,
}

impl ExtendedOres {
    /// 从已有注册表按稳定名称无恐慌绑定；未登记的槽位保持 `None`。
    pub fn from_registry(reg: &dyn BlockRegistry) -> Self {
        let get = |name: &str| reg.lookup(&format!("base:{name}"));
        Self {
            ores: EXTENDED_ORE_NAMES.map(|n| get(&format!("ore_{n}"))),
            ore_root_11: get("ore_root_11"),
            clump_ore: CLUMP_ORE_NAMES.map(get),
            outcrops: EXTENDED_OUTCROP_NAMES.map(|n| get(&format!("outcrop_{n}"))),
            gossan_rock: get("gossan_rock"),
        }
    }

    /// 按方块名查询（接受带或不带 `base:` 前缀）。
    pub fn get(&self, name: &str) -> Option<BlockId> {
        let short = name.strip_prefix("base:").unwrap_or(name);
        if short == "ore_root_11" {
            return self.ore_root_11;
        }
        if short == "gossan_rock" {
            return self.gossan_rock;
        }
        if let Some(ore) = short.strip_prefix("ore_") {
            let i = EXTENDED_ORE_NAMES.iter().position(|n| *n == ore)?;
            return self.ores[i];
        }
        if let Some(out) = short.strip_prefix("outcrop_") {
            let i = EXTENDED_OUTCROP_NAMES.iter().position(|n| *n == out)?;
            return self.outcrops[i];
        }
        let i = CLUMP_ORE_NAMES.iter().position(|n| *n == short)?;
        self.clump_ore[i]
    }

    /// 返回铁帽征兆岩编号；未登记时回退至基础红砂。
    pub fn gossan_or(&self, p: &Palette) -> BlockId {
        self.gossan_rock.unwrap_or(p.red_sand)
    }

    /// 在注册表末尾按需追加缺失的扩展矿石、矿根 11、矿团与露头定义，并返回完整绑定结果。
    pub fn register_missing(reg: &mut Registry) -> Result<Self, String> {
        for name in EXTENDED_ORE_NAMES {
            register_one(reg, &format!("ore_{name}"), 3000)?;
        }
        register_one(reg, "ore_root_11", UNBREAKABLE)?;
        for name in CLUMP_ORE_NAMES {
            register_one(reg, name, 3000)?;
        }
        for name in EXTENDED_OUTCROP_NAMES {
            register_one(reg, &format!("outcrop_{name}"), UNBREAKABLE)?;
        }
        Ok(Self::from_registry(reg))
    }
}

fn register_one(reg: &mut Registry, name: &str, break_ms: u32) -> Result<(), String> {
    let id = format!("base:{name}");
    if reg.lookup(&id).is_some() {
        return Ok(());
    }
    let mut def = BlockDef::solid(&id, 0);
    def.break_ms = break_ms;
    def.harvest = crate::harvest::harvest_req(name);
    reg.register(def).map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_registry_keeps_v1_ids_and_falls_back_safely() {
        let mut reg = Registry::new();
        let p = Palette::register(&mut reg).unwrap();
        assert_eq!(p.extended_ores.get("base:ore_silver"), None);
        assert_eq!(p.extended_ores.gossan_or(&p), p.red_sand);
        let ext = ExtendedOres::from_registry(&reg);
        assert!(ext.get("base:ore_tungsten").is_some());
        assert!(ext.get("outcrop_tungsten").is_some());
    }

    #[test]
    fn register_missing_fills_all_extended_slots_idempotently() {
        let mut reg = Registry::new();
        let _ = Palette::register(&mut reg).unwrap();
        let ext = ExtendedOres::register_missing(&mut reg).unwrap();
        assert_eq!(ext, ExtendedOres::register_missing(&mut reg).unwrap());
        for name in EXTENDED_ORE_NAMES {
            assert!(ext.get(&format!("base:ore_{name}")).is_some(), "{name}");
        }
        for name in CLUMP_ORE_NAMES {
            assert!(ext.get(&format!("base:{name}")).is_some(), "{name}");
        }
        for name in EXTENDED_OUTCROP_NAMES {
            assert!(ext.get(&format!("base:outcrop_{name}")).is_some(), "{name}");
        }
        assert!(ext.ore_root_11.is_some());
    }
}
