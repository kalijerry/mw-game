//! 从 `pack` 拆出：`enabled_ids`、`from_flags`、`sandbox_only` 等。

use super::*;

impl PackConfig {
    /// 开着的内置开关对应的包标识（工厂开关对应八个包）。
    /// 开关到包标识的映射只在这里写一次，清单和实例装配都从它出发。
    pub fn enabled_ids(&self) -> Vec<&'static str> {
        let mut ids = Vec::new();
        if self.enable_factory {
            // 工厂开关带八个包：五个接线包，加上终局与魔法（分片物品与占位方块）和方块状态。
            ids.extend([
                "blocks",
                "endgame",
                "fluidfield",
                "logistics",
                "machine",
                "magic",
                "power",
                "structure",
            ]);
        }
        if self.enable_vault {
            ids.push("vault");
        }
        if self.enable_farm {
            ids.push("farm");
        }
        if self.enable_husbandry {
            ids.push("husbandry");
        }
        if self.enable_combat {
            // 战斗开关带经济包：精英奖励袋由它开出。
            ids.extend(["combat", "economy"]);
        }
        for (on, id) in [
            (self.enable_waypoints, "waypoints"),
            (self.enable_claims, "claims"),
            (self.enable_diet, "diet"),
            (self.enable_survey, "survey"),
        ] {
            if on {
                ids.push(id);
            }
        }
        ids
    }

    /// 按显式开关构造配置，不挂载额外玩法包。
    pub fn from_flags(
        enable_factory: bool,
        enable_vault: bool,
        enable_farm: bool,
        enable_husbandry: bool,
        enable_combat: bool,
    ) -> Self {
        Self {
            enable_factory,
            enable_vault,
            enable_farm,
            enable_husbandry,
            enable_combat,
            ..Self::sandbox_only()
        }
    }

    /// 仅启用基础沙盒：关闭全部内置玩法包，也不挂载额外包。
    pub fn sandbox_only() -> Self {
        Self {
            enable_factory: false,
            enable_vault: false,
            enable_farm: false,
            enable_husbandry: false,
            enable_combat: false,
            enable_waypoints: false,
            enable_claims: false,
            enable_diet: false,
            enable_survey: false,
            edition: Default::default(),
            packs: Vec::new(),
        }
    }

    /// 仅挂载给定的额外玩法包（关闭内置开关），便于验证空包或第三方包生命周期。
    pub fn with_packs(packs: Vec<Box<dyn GameplayPack>>) -> Self {
        Self {
            packs,
            ..Self::sandbox_only()
        }
    }
}
