//! 机动物理相关物品键与纯规则可选键常量（不重复登记生态 PR 的弹跳木耳方块）。

/// 跃迁珍珠物品键名。
pub const WARP_PEARL_ITEM: &str = "warp_pearl";
/// 小型弹跳木耳可选方块键名（待生态 PR 合并后自动衔接）。
pub const BOUNCE_FUNGUS_SMALL_KEY: &str = "bounce_fungus_small";
/// 大型弹跳木耳可选方块键名（待生态 PR 合并后自动衔接）。
pub const BOUNCE_FUNGUS_LARGE_KEY: &str = "bounce_fungus_large";

/// 判断方块键名或全名是否属于弹跳木耳（不登记方块，仅作纯规则查找）。
pub fn is_bounce_fungus_key(name: &str) -> bool {
    let bare = name.strip_prefix("base:").unwrap_or(name);
    let key = bare.split(':').next().unwrap_or(bare);
    matches!(key, BOUNCE_FUNGUS_SMALL_KEY | BOUNCE_FUNGUS_LARGE_KEY)
}
