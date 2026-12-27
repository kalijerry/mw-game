//! 底座四幕主线的稳定标识、配方语义、几何规格、首领数值与近战伤害表。

use mw_coord::Coord;

/// 主世界维度标识。
pub const OVERWORLD_DIM: &str = "base:overworld";
/// 炽隙维度标识。
pub const CINDER_RIFT_DIM: &str = "base:cinder_rift";
/// 终境虚空圣所维度标识。
pub const VOID_SANCTUM_DIM: &str = "base:void_sanctum";
/// 炽隙维度生成器预设名。
pub const CINDER_RIFT_PRESET: &str = "cinder_rift";
/// 终境虚空圣所生成器预设名。
pub const VOID_SANCTUM_PRESET: &str = "void_sanctum";

/// 权威主线账本存档域名。
pub const MAINLINE_SAVE_DOMAIN: &str = "authority-mainline";
/// 权威主线账本存档格式版本。
pub const MAINLINE_SAVE_VERSION: u32 = 1;

/// 深层晶矿方块标识。
pub const BLOCK_ORE_DEEP_CRYSTAL: &str = "base:ore_deep_crystal";
/// 裂隙岩方块标识。
pub const BLOCK_RIFT_STONE: &str = "base:rift_stone";
/// 炽隙传送门门面方块标识。
pub const BLOCK_CINDER_PORTAL: &str = "base:cinder_portal";
/// 圣所砖方块标识。
pub const BLOCK_SANCTUM_BRICK: &str = "base:sanctum_brick";
/// 未点亮圣所门座方块标识。
pub const BLOCK_SANCTUM_PEDESTAL: &str = "base:sanctum_pedestal";
/// 已点亮圣所门座方块标识。
pub const BLOCK_SANCTUM_PEDESTAL_LIT: &str = "base:sanctum_pedestal_lit";
/// 终境圣所传送门门面方块标识。
pub const BLOCK_SANCTUM_PORTAL: &str = "base:sanctum_portal";
/// 护盾晶柱方块标识。
pub const BLOCK_SANCTUM_CRYSTAL: &str = "base:sanctum_crystal";
/// 归途星门门面方块标识。
pub const BLOCK_RETURN_PORTAL: &str = "base:return_portal";

/// 全部底座主线方块标识，顺序与默认资源包及沙盒末尾追加顺序一致。
pub const MAINLINE_BLOCKS: [&str; 9] = [
    BLOCK_ORE_DEEP_CRYSTAL,
    BLOCK_RIFT_STONE,
    BLOCK_CINDER_PORTAL,
    BLOCK_SANCTUM_BRICK,
    BLOCK_SANCTUM_PEDESTAL,
    BLOCK_SANCTUM_PEDESTAL_LIT,
    BLOCK_SANCTUM_PORTAL,
    BLOCK_SANCTUM_CRYSTAL,
    BLOCK_RETURN_PORTAL,
];

/// 深层晶石物品键。
pub const ITEM_DEEP_CRYSTAL: &str = "deep_crystal";
/// 深晶镐物品键。
pub const ITEM_CRYSTAL_PICK: &str = "crystal_pick";
/// 深晶剑物品键。
pub const ITEM_CRYSTAL_SWORD: &str = "crystal_sword";
/// 深晶头盔物品键。
pub const ITEM_CRYSTAL_HELMET: &str = "crystal_helmet";
/// 深晶胸甲物品键。
pub const ITEM_CRYSTAL_CHESTPLATE: &str = "crystal_chestplate";
/// 深晶护腿物品键。
pub const ITEM_CRYSTAL_LEGGINGS: &str = "crystal_leggings";
/// 深晶靴物品键。
pub const ITEM_CRYSTAL_BOOTS: &str = "crystal_boots";
/// 裂隙岩物品键。
pub const ITEM_RIFT_STONE: &str = "rift_stone";
/// 裂隙引燃器物品键。
pub const ITEM_RIFT_IGNITER: &str = "rift_igniter";
/// 炽隙碎片物品键。
pub const ITEM_CINDER_SHARD: &str = "cinder_shard";
/// 裂隙尘物品键。
pub const ITEM_RIFT_DUST: &str = "rift_dust";
/// 圣所定位器物品键。
pub const ITEM_SANCTUM_LOCATOR: &str = "sanctum_locator";
/// 圣所密钥物品键。
pub const ITEM_SANCTUM_KEY: &str = "sanctum_key";
/// 圣所奖杯物品键。
pub const ITEM_SANCTUM_TROPHY: &str = "sanctum_trophy";

/// 全部底座主线物品键，顺序与沙盒末尾 `mainline` 主题一致。
pub const MAINLINE_ITEMS: [&str; 14] = [
    ITEM_DEEP_CRYSTAL,
    ITEM_CRYSTAL_PICK,
    ITEM_CRYSTAL_SWORD,
    ITEM_CRYSTAL_HELMET,
    ITEM_CRYSTAL_CHESTPLATE,
    ITEM_CRYSTAL_LEGGINGS,
    ITEM_CRYSTAL_BOOTS,
    ITEM_RIFT_STONE,
    ITEM_RIFT_IGNITER,
    ITEM_CINDER_SHARD,
    ITEM_RIFT_DUST,
    ITEM_SANCTUM_LOCATOR,
    ITEM_SANCTUM_KEY,
    ITEM_SANCTUM_TROPHY,
];

/// 裂隙引燃器工作台配方语义：1 铁锭 + 1 深层晶石。
pub const RIFT_IGNITER_RECIPE: [(&str, u32); 2] = [("iron_ingot", 1), (ITEM_DEEP_CRYSTAL, 1)];
/// 圣所定位器工作台配方语义：1 炽隙碎片 + 1 裂隙尘。
pub const SANCTUM_LOCATOR_RECIPE: [(&str, u32); 2] = [(ITEM_CINDER_SHARD, 1), (ITEM_RIFT_DUST, 1)];
/// 圣所密钥工作台配方语义：1 炽隙碎片 + 1 深层晶石 + 1 裂隙尘。
pub const SANCTUM_KEY_RECIPE: [(&str, u32); 3] = [
    (ITEM_CINDER_SHARD, 1),
    (ITEM_DEEP_CRYSTAL, 1),
    (ITEM_RIFT_DUST, 1),
];

/// 炽隙守卫实体种类标识。
pub const ENTITY_RIFT_SENTINEL: &str = "base:rift_sentinel";
/// 界核守卫首领实体种类标识。
pub const ENTITY_SANCTUM_WARDEN: &str = "base:sanctum_warden";

/// 全部底座主线实体种类标识。
pub const MAINLINE_ENTITIES: [&str; 2] = [ENTITY_RIFT_SENTINEL, ENTITY_SANCTUM_WARDEN];

/// 裂隙门外框水平总宽（格）。
pub const PORTAL_WIDTH: i32 = 4;
/// 裂隙门外框垂直总高（格）。
pub const PORTAL_HEIGHT: i32 = 5;
/// 裂隙门内部开口水平宽（格）。
pub const PORTAL_INTERIOR_WIDTH: i32 = 2;
/// 裂隙门内部开口垂直高（格）。
pub const PORTAL_INTERIOR_HEIGHT: i32 = 3;
/// 裂隙门最少所需裂隙岩块数（四角可选）。
pub const PORTAL_MIN_FRAME_BLOCKS: usize = 10;
/// 踏入传送门后的防乒乓冷却时长（毫秒）。
pub const PORTAL_COOLDOWN_MS: u64 = 1_500;

/// 圣所锚点距原点的最小水平距离（格）。
pub const SANCTUM_MIN_DIST: Coord = 256;
/// 圣所锚点距原点的最大水平距离（格）。
pub const SANCTUM_MAX_DIST: Coord = 512;
/// 圣所结构底面最低高度（格）。
pub const SANCTUM_MIN_Y: Coord = 24;
/// 圣所结构顶部最高高度（格）。
pub const SANCTUM_MAX_Y: Coord = 32;
/// 圣所锚点默认地下高度（格）。
pub const SANCTUM_DEFAULT_Y: Coord = 24;
/// 圣所密室外边长（格）。
pub const SANCTUM_CHAMBER_SIZE: i32 = 11;
/// 圣所正交门座数量。
pub const PEDESTAL_COUNT: usize = 4;
/// 终境竞技场护盾晶柱数量。
pub const CRYSTAL_COUNT: usize = 4;

/// 炽隙守卫最大生命值。
pub const RIFT_SENTINEL_MAX_HP: u32 = 40;
/// 炽隙守卫单次近战伤害。
pub const RIFT_SENTINEL_DAMAGE: u32 = 5;
/// 炽隙守卫近战攻击冷却（毫秒）。
pub const RIFT_SENTINEL_ATTACK_COOLDOWN_MS: u64 = 1_200;

/// 界核守卫最大生命值。
pub const WARDEN_MAX_HP: u32 = 200;
/// 晶柱存活时界核守卫的伤害减免百分比。
pub const WARDEN_SHIELD_REDUCTION_PCT: u32 = 75;
/// 晶柱存活时界核守卫每次回复的生命值。
pub const WARDEN_REGEN_HP: u32 = 2;
/// 晶柱存活时界核守卫的回复周期（毫秒）。
pub const WARDEN_REGEN_INTERVAL_MS: u64 = 1_000;
/// 界核守卫一阶段单次攻击伤害。
pub const WARDEN_P1_DAMAGE: u32 = 6;
/// 界核守卫二阶段单次攻击伤害。
pub const WARDEN_P2_DAMAGE: u32 = 10;
/// 界核守卫一阶段攻击前摇（毫秒）。
pub const WARDEN_P1_WINDUP_MS: u64 = 600;
/// 界核守卫二阶段攻击前摇（毫秒）。
pub const WARDEN_P2_WINDUP_MS: u64 = 400;
/// 界核守卫一阶段攻击冷却（毫秒）。
pub const WARDEN_P1_COOLDOWN_MS: u64 = 1_800;
/// 界核守卫二阶段攻击冷却（毫秒）。
pub const WARDEN_P2_COOLDOWN_MS: u64 = 1_200;

/// 空手基础近战伤害。
pub const FIST_MELEE_DAMAGE: u32 = 1;
/// 深晶剑近战伤害。
pub const CRYSTAL_SWORD_DAMAGE: u32 = 10;

/// 按手持物品键查询底座主线近战伤害（支持带或不带 `base:` 前缀）。
pub fn melee_damage(item_key: Option<&str>) -> u32 {
    let key = item_key
        .map(|raw| raw.strip_prefix("base:").unwrap_or(raw))
        .unwrap_or("");
    match key {
        ITEM_CRYSTAL_SWORD => CRYSTAL_SWORD_DAMAGE,
        "iron_sword" => 7,
        "bronze_sword" | "copper_sword" => 6,
        "stone_sword" | ITEM_CRYSTAL_PICK => 5,
        "wooden_sword" => 4,
        _ => mw_gear::tools_modular_tools_later::cleaver_damage(key).unwrap_or(FIST_MELEE_DAMAGE),
    }
}
