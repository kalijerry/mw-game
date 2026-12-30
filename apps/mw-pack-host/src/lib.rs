//! 两种宿主共享的存档记录键、世界配置分组与组合校验，不启动任何玩法系统。
//! 包清单本身由 `mw-packs` 的注册表生成（各 `mw-mod-*` 自己的 `MANIFEST`），不在此重复。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

/// 本代启用的包。记录缺失时才兼容历史字段，空串表示明确选择纯底座。
pub const ACTIVE_KEY: &str = "packs.active";

/// 工厂总开关对应的完整清单，顺序沿用客户端历史登记顺序。
pub const FACTORY_PACKS: &[&str] = &[
    "blocks",
    "endgame",
    "fluidfield",
    "logistics",
    "machine",
    "magic",
    "power",
    "structure",
];

/// 工厂总开关和库网配方的组合错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PackGroupError {
    /// 启用了部分工厂包。
    IncompleteFactory,
    /// 启用了库网，但未启用工厂。
    VaultNeedsFactory,
}

impl std::fmt::Display for PackGroupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::IncompleteFactory => "服务端工厂玩法包清单不完整",
            Self::VaultNeedsFactory => "库网玩法包 vault 需要工厂",
        })
    }
}

impl std::error::Error for PackGroupError {}

/// 核对所选标识。工厂组必须全开或全关，库网必须和完整工厂组一起启用。
pub fn validate_pack_groups(contains: impl Fn(&str) -> bool) -> Result<(), PackGroupError> {
    let count = FACTORY_PACKS.iter().filter(|id| contains(id)).count();
    if count != 0 && count != FACTORY_PACKS.len() {
        return Err(PackGroupError::IncompleteFactory);
    }
    if contains("vault") && count == 0 {
        return Err(PackGroupError::VaultNeedsFactory);
    }
    Ok(())
}

/// 世界配置沿用工厂总开关，实际握手清单仍逐项列出接线模块与版本。
pub fn profile_packs(plan: &mw_runtime::PackPlan) -> std::collections::BTreeSet<String> {
    plan.ordered
        .iter()
        .map(|m| {
            if FACTORY_PACKS.contains(&m.id) {
                "factory"
            } else {
                m.id
            }
            .to_owned()
        })
        .collect()
}
