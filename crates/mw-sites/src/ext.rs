//! 供可选玩法包/模组挂载的只读结构扩展接口（底座零反向依赖）。
//!
//! `mw-sites` 在空 [`SitePackExt::default`] 下纯底座 100% 完整可玩；
//! 可选玩法包或宿主可通过注册额外原型、房间变体与掉落钩子进行无耦合扩展。

use crate::ir::{Piece, Tag};
use crate::loot_huts::LootEntry;
use crate::plan::Tier;
use crate::socket::{Port, SocketClass};
use mw_worldgen::biome::Biome;

/// 宝箱战利品池标识（与 `CHEST_*` 标签常量一致）。
pub type LootPoolId = u16;

/// 可选战利品扩展回调签名（纯函数指针，保持 `Send + Sync`）。
pub type LootHookFn =
    fn(seed: i64, version: u32, site_id: u64, pool_id: LootPoolId) -> Vec<LootEntry>;

/// 可选扩展追加的建筑/地牢/奇观原型元数据。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArchetypeDef {
    /// 全局唯一原型标识。
    pub id: &'static str,
    /// 所属宏观层级。
    pub tier: Tier,
    /// 权重（`0` 表示禁用）。
    pub weight: u64,
    /// 允许生成的最小距原点水平半径（格）。
    pub min_radius: i64,
    /// 允许生成的生态清单（空切片表示不限生态）。
    pub allowed_biomes: &'static [Biome],
}

impl ArchetypeDef {
    /// 判定该扩展原型在指定层级、坐标与生态下是否符合准入条件。
    pub fn matches(&self, tier: Tier, center: [i64; 2], biome: Biome) -> bool {
        if self.tier != tier || self.weight == 0 {
            return false;
        }
        let r = i128::from(self.min_radius.max(0));
        let d2 = i128::from(center[0]) * i128::from(center[0])
            + i128::from(center[1]) * i128::from(center[1]);
        if d2 < r * r {
            return false;
        }
        self.allowed_biomes.is_empty() || self.allowed_biomes.contains(&biome)
    }
}

/// 可选扩展向既有 [`SocketClass`] 池追加的房间模块变体。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomModuleDef {
    /// 模块短标识符。
    pub id: &'static str,
    /// 目标端口连接类别。
    pub socket: SocketClass,
    /// 局部包围盒最小角（含）。
    pub min: [i16; 3],
    /// 局部包围盒最大角（含）。
    pub max: [i16; 3],
    /// 对外连接端口列表。
    pub ports: &'static [Port],
    /// 基础几何原语列表。
    pub pieces: &'static [Piece],
    /// 语义扩展标签（如 `Tag::DarkChamber`、`Tag::InscriptionAltar`）。
    pub tags: &'static [Tag],
}

/// 供可选玩法包/模组挂载的只读扩展接口（底座零反向依赖）。
#[derive(Clone, Default)]
pub struct SitePackExt {
    /// 追加建筑/地牢/奇观原型。
    pub extra_archetypes: Vec<ArchetypeDef>,
    /// 向既有 `SocketClass` 池追加可选房间变体。
    pub extra_modules: Vec<RoomModuleDef>,
    /// 为封存宝箱按池 ID 追加可选掉落表（无玩法包时回退纯底座表）。
    pub extra_loot: Vec<(LootPoolId, LootHookFn)>,
}

impl SitePackExt {
    /// 构造空扩展表（纯底座默认模式）。
    pub fn empty() -> Self {
        Self::default()
    }

    /// 若未注册任何扩展项，返回 `true`。
    pub fn is_empty(&self) -> bool {
        self.extra_archetypes.is_empty()
            && self.extra_modules.is_empty()
            && self.extra_loot.is_empty()
    }

    /// 查询满足层级、坐标与生态约束的扩展原型列表。
    pub fn matching_archetypes(
        &self,
        tier: Tier,
        center: [i64; 2],
        biome: Biome,
    ) -> Vec<&ArchetypeDef> {
        self.extra_archetypes
            .iter()
            .filter(|def| def.matches(tier, center, biome))
            .collect()
    }

    /// 查询指定 [`SocketClass`] 下的全部可选房间变体。
    pub fn modules_for(&self, socket: SocketClass) -> Vec<&RoomModuleDef> {
        self.extra_modules
            .iter()
            .filter(|m| m.socket == socket)
            .collect()
    }

    /// 在纯底座战利品结果上按注册顺序叠加匹配的扩展掉落钩子。
    pub fn apply_loot(
        &self,
        pool_id: LootPoolId,
        seed: i64,
        version: u32,
        site_id: u64,
        mut base: Vec<LootEntry>,
    ) -> Vec<LootEntry> {
        for &(target, hook) in &self.extra_loot {
            if target == pool_id {
                base.extend(hook(seed, version, site_id, pool_id));
            }
        }
        base
    }
}
