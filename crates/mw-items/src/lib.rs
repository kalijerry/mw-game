//! 物品、背包与合成的数据模型。不依赖窗口、图形或运行框架。
//!
//! 职责：物品定义与注册表、堆叠与增容倍数、玩家背包与各类槽位、合成与配方查询、
//! 生产流程图、背包扩容、整理与拿放规则、存档编码，以及若干工具与装备的数据规则。
//!
//! 不做：不绘制界面、不读取输入、不读写文件或网络，也不推进游戏时间；
//! 同样的输入得到同样的结果。
//!
//! 依赖边界：只依赖 `mw-enchant`（铭刻附魔纯规则与 `ench.v1`）、`mw-gear`（饰品槽的装备定义）
//! 和 `mw-payload`（附加数据的载荷与键），以及 `serde`、`serde_json`（数据表解析与存档）。
#![warn(missing_docs)]

pub mod access_tags;
pub mod armor;
pub mod armor_cosmetics;
pub mod armor_dye;
pub mod banner_crest;
mod banner_crest_codec;
mod banner_crest_patterns;
pub mod bom;
pub mod bookmark;
pub mod bookmark_preset;
pub mod bound_chest;
pub mod bundle;
mod catalog;
pub mod craft_plan;
pub mod data;
pub mod enchant;
pub mod enchant_stats;
pub mod expand;
mod field_gear;
pub mod fill_plan;
pub mod flow;
pub mod food;
/// 合成格：随身 2×2 与工作台 3×3 的摆放与配方匹配。
pub mod grid;
mod grid_tool;
/// 固定格数的物品容器，背包、箱子等共用。
pub mod inventory;
pub mod item;
/// 配方查询：缺料计算、制作与用途列表、物品搜索。
pub mod lookup;
mod modular_armor;
mod modular_tool;
pub mod pack_upgrades;
pub mod payload;
/// 零依赖中文名称拼音匹配（全拼、首字母、前缀与多音字词组读音）。
pub mod pinyin;
/// 玩家随身状态：背包、指针、手持格与各类槽位。
pub mod player;
pub mod player_armor;
pub mod player_trinkets;
pub mod portable_box;
pub mod recipe;
pub mod recipe_data;
mod resource;
/// 存档编码：物品按字符串标识写入，读回时重新解析编号。
pub mod save;
mod saved_order;
pub use resource::{is_variant, resource_name_of, split_resource_name, MAX_RESOURCE_NAME};
pub use saved_order::{decode_order, encode_order, ORDER_DOMAIN};
/// 配方图鉴检索语法、实时可合成筛选、排序与变体折叠索引。
pub mod search;
pub mod smithing_trim;
/// 背包整理：合并同种物品，按类别与标识排序。
pub mod sort;
pub mod source;
pub mod stations;
pub mod storage;
pub mod survival_qol;
pub mod tool;
pub mod tools_animated_doors_later;
pub mod tools_backpacks;
pub mod tools_block_variants_later_1;
pub mod tools_block_variants_later_2;
pub mod tools_catwalks_later;
pub mod tools_display_furniture_later;
pub mod tools_expedition_pack_later;
pub mod tools_floodlights_later;
pub mod tools_floor_markings_later;
pub mod tools_guide_pages_later;
pub mod tools_inventory_sorting;
pub mod tools_inventory_sorting_later;
pub mod tools_look_at_info_later;
pub mod tools_map_waypoints;
pub mod tools_map_waypoints_later;
pub mod tools_misc;
pub mod tools_misc_later_1;
pub mod tools_misc_later_2;
pub mod tools_puzzle_vaults_later;
pub mod tools_trophies_later;
pub mod tools_utility_blocks_later;
/// 鼠标拿放规则：左键、右键、拖动与 Shift 移动对格和指针的改动。
pub mod transfer;
pub mod weapon;
mod work_modules;
pub mod xp_level;

pub use access_tags::{
    allowlist_contains, decode_allowlist, encode_allowlist, normalize_block_id, CAN_DESTROY_KEY,
    CAN_PLACE_ON_KEY,
};
pub use armor::{ArmorSlot, ArmorSpec, ArmorStats, ARMOR_KINDS, ARMOR_SLOTS, ARMOR_WEAR_KEY};
pub use armor_dye::{
    mix_armor_dye, mix_standard_dyes, wash_armor_dye, RgbColor, StandardDye, ARMOR_DYE_KEY,
};
pub use banner_crest::{
    BannerCrest, CrestError, CrestLayer, CrestPattern, CrestPatternTier, ShieldCrestPayload,
    BANNER_CREST_DOMAIN, BANNER_CREST_VERSION, MAX_CREST_LABEL_BYTES, MAX_CREST_LAYERS,
    SHIELD_CREST_DOMAIN,
};
pub use bom::{
    BomNode, BomOptions, BomRules, BomSummary, BomTarget, Catalyst, ContainerRemainder,
    Craftability, CycleGuard, IngredientPool, Leftover, ProcessKind, RawMaterial, StockSource,
    ToolDurability,
};
pub use bookmark::{
    BookmarkEntry, BookmarkError, BookmarkStore, GroupMode, PreferredRecipe, RecipeGroup,
    BOOKMARK_STORE_VERSION, MAX_BATCH_MULTIPLIER, MAX_SEARCH_HISTORY, MIN_BATCH_MULTIPLIER,
};
pub use bookmark_preset::{
    PresetError, PresetImportReport, RecipeGroupPreset, MAX_PRESET_BYTES, MAX_PRESET_ENTRIES,
    PRESET_VERSION,
};
pub use bound_chest::BoundChest;
pub use bundle::{BundleContents, BundleEntry, BundleSummary};
pub use catalog::Catalog;
pub use data::{DataId, ItemData};
pub use enchant::{PlayerProgress, ENCH_DATA_KEY};
pub use expand::Expand;
pub use food::Food;
pub use grid::Grid;
pub use inventory::Inventory;
pub use item::{Category, DataError, ItemDef, ItemId, ItemRegistry, ItemStack};
pub use modular_armor::ARMOR_PARTS_KEY;
pub use modular_tool::TOOL_PARTS_KEY;
pub use pinyin::{match_name, match_name_or_key, name_matches, NameMatch};
pub use player::PlayerInv;
pub use portable_box::{
    PortableBoxPayload, PortableBoxSlot, PortableBoxSummary, PORTABLE_PREVIEW_LIMIT,
};
pub use recipe::{Kind, Recipe, RecipeRegistry};
pub use search::{
    CatalogSlot, CatalogSort, CollapsibleGroup, CraftabilityCache, CraftableFilter, ItemSearchMeta,
    SearchQuery,
};
pub use smithing_trim::{
    apply_armor_trim, apply_smithing_upgrade, execute_smithing, execute_smithing_with_mode,
    parse_trim_material_item_key, parse_trim_template_item_key, preview_smithing,
    preview_smithing_with_mode, trim_material_item_key, trim_template_item_key,
    upgrade_durability_damage, ArmorTrim, GearSnapshot, SmithingError, SmithingInput,
    SmithingOperation, SmithingReject, SmithingResult, SmithingSlotConsume, TrimMaterial,
    TrimPattern, UpgradeRecipe, ARMOR_TRIM_KEY, TRIM_MATERIAL_PREFIX, TRIM_TEMPLATE_PREFIX,
};
pub use stations::{FluidRecipe, StationBook};
pub use storage::{
    StorageError, BOUND_CHEST_SLOTS, BUNDLE_DOMAIN, BUNDLE_MAX_WEIGHT, PORTABLE_BOX_DOMAIN,
    PORTABLE_BOX_SLOTS, STORAGE_COLORS, STORAGE_PAYLOAD_VERSION,
};
pub use tool::{ToolKind, ToolSpec, TOOL_WEAR_KEY};
pub use transfer::Cursor;
pub use weapon::{WeaponKind, WeaponSpec};
pub use work_modules::WORK_MODS_KEY;
