//! 特色方块机动物理的纯规则分类与可选键钩子（不含方块登记，避免与生态 PR 重复定义）。
//!
//! 统一覆盖粘液块、树干弹跳木耳（可选键钩子）、蜂蜜块、魂沙、蛛网与气泡柱的判定与数值参数。

/// 跃迁珍珠物品标识。
pub const WARP_PEARL_ITEM_KEY: &str = "warp_pearl";
/// 小型弹跳木耳可选方块键名（待生态 PR 合并后自动生效，本模块不重复登记）。
pub const BOUNCE_FUNGUS_SMALL_KEY: &str = "bounce_fungus_small";
/// 大型弹跳木耳可选方块键名（待生态 PR 合并后自动生效，本模块不重复登记）。
pub const BOUNCE_FUNGUS_LARGE_KEY: &str = "bounce_fungus_large";
/// 魂沙方块键名。
pub const SOUL_SAND_KEY: &str = "soul_sand";
/// 蛛网方块键名。
pub const COBWEB_KEY: &str = "cobweb";
/// 上升气泡柱方块键名。
pub const BUBBLE_COLUMN_UP_KEY: &str = "bubble_column_up";
/// 下降气泡柱方块键名。
pub const BUBBLE_COLUMN_DOWN_KEY: &str = "bubble_column_down";

/// 气泡柱方向。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum BubbleColumn {
    /// 非气泡柱。
    #[default]
    None,
    /// 上升气泡柱（浮力抬升并支持跃迁珍珠静滞悬浮）。
    Up,
    /// 下降气泡柱（向下牵引）。
    Down,
}

/// 身体重叠时产生精细减速与免摔伤的阻滞介质。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DragZone {
    /// 无特殊阻滞。
    #[default]
    None,
    /// 蛛网：显著降低水平与竖直速度并重置坠落高度。
    Cobweb,
}

/// 可触发垂直弹跳的表面种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BounceKind {
    /// 粘液块：非潜行反弹免伤，潜行抑弹（保留既有 `slime_honey` 契约）。
    Slime,
    /// 小型弹跳木耳：轻度垫跳，潜行落面抑弹免伤。
    FungusSmall,
    /// 大型弹跳木耳：强力跳台弹跳，潜行落面抑弹免伤。
    FungusLarge,
}

/// 单种弹性表面的反弹系数与潜行规则。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BounceProfile {
    /// 落地垂直速度反弹恢复倍率。
    pub ratio: f32,
    /// 低于该入射速度时不重复微弹。
    pub min_speed: f32,
    /// 达到起弹阈值后的最低向上初速度（格/秒），用于跳台感弹跳。
    pub min_boost_speed: f32,
    /// 潜行落面是否抑制弹跳。
    pub sneak_suppresses: bool,
    /// 潜行落面抑弹时是否仍豁免坠落伤害。
    pub sneak_exempts_fall: bool,
}

/// 去掉 `base:` 命名空间和 `:状态` 后缀，得到方块标准短名。
pub fn bare_block_key(name: &str) -> &str {
    let stripped = name.strip_prefix("base:").unwrap_or(name);
    stripped.split(':').next().unwrap_or(stripped)
}

/// 判断方块名对应的弹性表面类型；不登记方块，只做可选键识别。
pub fn bounce_kind(name: &str) -> Option<BounceKind> {
    match bare_block_key(name) {
        "slime_block" => Some(BounceKind::Slime),
        BOUNCE_FUNGUS_SMALL_KEY => Some(BounceKind::FungusSmall),
        BOUNCE_FUNGUS_LARGE_KEY => Some(BounceKind::FungusLarge),
        _ => None,
    }
}

/// 查询指定弹性表面的纯规则反弹参数。
pub const fn bounce_profile(kind: BounceKind) -> BounceProfile {
    match kind {
        BounceKind::Slime => BounceProfile {
            ratio: 0.85,
            min_speed: 1.0,
            min_boost_speed: 0.0,
            sneak_suppresses: true,
            sneak_exempts_fall: false,
        },
        BounceKind::FungusSmall => BounceProfile {
            ratio: 0.65,
            min_speed: 0.9,
            min_boost_speed: 4.5,
            sneak_suppresses: true,
            sneak_exempts_fall: true,
        },
        BounceKind::FungusLarge => BounceProfile {
            ratio: 1.0,
            min_speed: 0.7,
            min_boost_speed: 10.5,
            sneak_suppresses: true,
            sneak_exempts_fall: true,
        },
    }
}

/// 计算一次落地碰撞的弹跳结果 `(反弹后垂直速度, 是否豁免坠落伤害)`。
pub fn resolve_bounce(
    kind: BounceKind,
    impact_speed: f32,
    crouching: bool,
    terminal_speed: f32,
) -> (f32, bool) {
    let p = bounce_profile(kind);
    if crouching && p.sneak_suppresses {
        return (0.0, p.sneak_exempts_fall);
    }
    if impact_speed <= p.min_speed {
        return (0.0, true);
    }
    let vy = (impact_speed * p.ratio)
        .max(p.min_boost_speed)
        .min(terminal_speed);
    (vy, true)
}

/// 判断方块名是否为蜂蜜块。
pub fn is_honey_block(name: &str) -> bool {
    bare_block_key(name) == "honey_block"
}

/// 判断方块名是否为魂沙。
pub fn is_soul_sand(name: &str) -> bool {
    bare_block_key(name) == SOUL_SAND_KEY
}

/// 判断方块名是否为蛛网。
pub fn is_cobweb(name: &str) -> bool {
    bare_block_key(name) == COBWEB_KEY
}

/// 判断方块名对应的气泡柱方向（支持 `bubble_column_up/down` 及 `bubble_column:up/down`）。
pub fn bubble_column_kind(name: &str) -> BubbleColumn {
    let stripped = name.strip_prefix("base:").unwrap_or(name);
    match stripped {
        BUBBLE_COLUMN_UP_KEY | "bubble_column:up" | "bubble_column" => BubbleColumn::Up,
        BUBBLE_COLUMN_DOWN_KEY | "bubble_column:down" => BubbleColumn::Down,
        _ => BubbleColumn::None,
    }
}

/// 供服务端坠落结算复用的免伤判定：覆盖粘液块、弹跳木耳、蛛网与气泡柱。
pub fn is_mobility_fall_safe(name: &str, crouching: bool) -> bool {
    if is_cobweb(name) || bubble_column_kind(name) != BubbleColumn::None {
        return true;
    }
    if let Some(kind) = bounce_kind(name) {
        let p = bounce_profile(kind);
        return !crouching || p.sneak_exempts_fall;
    }
    false
}
