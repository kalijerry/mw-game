//! 玩法包的宿主无关接线：内容声明（方块、物品、配方、生物种类）与按装配计划汇总的注册表。
//!
//! 单机（`mw-play`）与独立服务端（`mw-network`）都经本包取得“有哪些包、各自带什么内容”，
//! 不再各抄一份清单。本包是编排层：依赖接线模块的宿主无关入口（`mw-mod-*::host`）与静态清单
//! （`mw-pack-host`），不含图形、窗口、网络，也不持有任何世界状态。
//! 每个包一个文件实现 [`PackContent`]，在 [`builtin`] 里登记一行，按特性开关编译。
//! 设计见 `docs/design/foundation/pack-wiring.md`。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

#[cfg(feature = "area")]
pub mod area;
#[cfg(feature = "blocks")]
mod blocks;
mod builtin;
#[cfg(feature = "blocks")]
pub mod camera;
#[cfg(feature = "combat")]
mod combat;
#[cfg(feature = "blocks")]
pub mod command_post;
pub mod edition;
/// 从原料出发推算做得出什么，给宿主的可达性测试用。
#[cfg(feature = "machine")]
pub use mw_content::survival;
#[cfg(feature = "endgame")]
mod endgame;
/// 废城探险固定地图：生成阶段与站点类型，供宿主接线（受独立 `expedition` 特性门控）。
#[cfg(feature = "expedition")]
pub mod expedition;
#[cfg(feature = "farm")]
mod farm;
mod gate;
/// 门网络同源门面（转发自 `mw-mod-gates`，供 `mw-play` 与 `mw-network` 合规接入）。
#[cfg(feature = "gates")]
pub mod gates {
    pub use mw_mod_gates::{
        address_text, parse_address, Address, Ends, GateEvent, GatesModule, GatesSnapshot,
        LinkPhase, GATES_ID, MANIFEST,
    };
}
#[cfg(feature = "husbandry")]
mod husbandry;
#[cfg(feature = "diet")]
pub use mw_mod_diet::{KitchenView, KITCHEN_SITES_ID};
#[cfg(feature = "husbandry")]
pub use mw_mod_husbandry::{
    HusbandrySnapshot as ApiaryView, APIARY_SITES_ID, NEAR_BLOCKS as APIARY_PROBES,
};
mod intent;
pub mod lamps;
#[cfg(feature = "logistics")]
mod logistics;
#[cfg(feature = "machine")]
mod machine;
#[cfg(feature = "magic")]
mod magic;
/// 魔法失稳停机、里程碑与主线通关判定系统及只读门面。
#[cfg(feature = "magic")]
pub mod magic_progress;
#[cfg(feature = "naval")]
pub mod naval;
mod physics;
/// 任务书的默认章节与规则类型。
pub mod quests;
#[cfg(feature = "magic")]
mod quiet;
#[cfg(feature = "blocks")]
pub mod rack;
#[cfg(feature = "machine")]
pub mod realm_trophy;
mod registry;
pub mod server;
mod site_page;
mod sites;
#[cfg(feature = "magic")]
mod sites_magic;
/// 勘测图层同源门面（转发自 `mw-mod-survey`，供 `mw-play` 与 `mw-network` 合规接入）。
#[cfg(feature = "survey")]
pub mod survey {
    pub use mw_mod_survey::{
        apply_layer_delta, deposit_view, export_layer_delta, layer_hash, merge_entry,
        merge_vein_meta, record_survey_meta, DepositInfo, DepositSurveyWorld, Entry, FieldInfo,
        Layer, Reading, SiteKey, SiteKind, VeinMeta, DETECTOR_RANGE, SURVEY_ID,
    };
}
#[cfg(feature = "structure")]
mod structure;
#[cfg(feature = "machine")]
mod usable;
#[cfg(feature = "vault")]
mod vault;
#[cfg(feature = "blocks")]
pub mod vehicle;
#[cfg(feature = "machine")]
pub use usable::mark_windows;
#[cfg(feature = "worldext")]
mod worldext;

pub use builtin::builtin;
pub use edition::Edition;
pub use gate::{LabView, PlaceRules, TeamView};
pub use intent::{base_material_items, translate_intent, MAX_INTENT_FIELD};
#[cfg(feature = "logistics")]
pub use logistics::{register_drawer_blocks, register_frequency_chest};
#[cfg(feature = "machine")]
pub use machine::{grindstone_products, register_machine_bodies, GRINDSTONE};
#[cfg(feature = "magic")]
pub use magic_progress::{
    magic_victory_snapshot, magic_warp_view, verify_base_spectra_no_arbitrage,
    MagicProgressSnapshot, MagicVictorySettled, MagicVictorySnapshot, WarpView, MAGIC_VICTORY_ID,
};
/// 数独、序列记忆与排查板的站点视图与目标名，宿主据此出货。
#[cfg(feature = "blocks")]
pub use mw_mod_blocks::puzzles::site::{PuzzleView, PUZZLE_ID};
#[cfg(feature = "culture")]
pub use mw_mod_culture::{
    CultureView, Part as LabPart, CULTURE_ID as LAB_ID, PART_BLOCKS as LAB_PARTS,
};
/// 被动农区机器要看周围方块，宿主用这些登记世界读取。
#[cfg(feature = "farm")]
pub use mw_mod_farm::{
    FarmDeviceView, FarmManagerView, GreenhouseView, DEVICE_PROBES, FARM_DEVICES_ID,
    FARM_MANAGER_ID, FRAME_BLOCK, GREENHOUSE_STATION_ID,
};
/// 谐木苗床。
#[cfg(feature = "magic")]
pub use mw_mod_magic::garden::{Garden, GARDEN_ID};
#[cfg(feature = "magic")]
pub use mw_mod_magic::{
    AltarView, BeamView, BrewView, DistillView, FurnaceView, GeneratorView, TableView, ALTAR_ID,
    BEAM_ID, BREW_ID, DISTILL_ID, FURNACE_ID, GENERATOR_ID, TABLE_ID,
};
/// 改装舱。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{
    AugmentPodView, AUGMENT_BLOCK, AUGMENT_ESSENCES, AUGMENT_ESSENCE_CAP, AUGMENT_ID, AUGMENT_SLOTS,
};
/// 充谐台。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{ChargerView, CHARGER_BLOCK, CHARGER_ID};
#[cfg(feature = "magic")]
pub use mw_mod_magic::{DyeView, EnrichView, SewingView, DYE_ID, ENRICH_ID, SEWING_ID};
/// 元胞阵核。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{LatticeView, LATTICE_ID};
/// 区域种植装置。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{PlanterView, PLANTER_ID, PLANTER_SEEDS};
/// 区域种植装置种下、还在地里的作物格与种子名；农田宿主按它建地块。
#[cfg(feature = "magic")]
pub fn planted(sim: &mw_runtime::World) -> Vec<([mw_runtime::Coord; 3], &'static str)> {
    let Some((_, views)) = sim.snapshot::<mw_runtime::sites::SiteViews<PlanterView>>() else {
        return Vec::new();
    };
    views
        .iter()
        .flat_map(|(p, v)| {
            v.sown.iter().map(move |&(offset, seed)| {
                let [x, y, z] = offset.map(mw_runtime::Coord::from);
                ([p.x + x, p.y + y, p.z + z], seed)
            })
        })
        .collect()
}
/// `pos` 处充谐台上的刚、流、炽、蚀；那里没有充谐台为 `None`。
#[cfg(feature = "magic")]
pub fn charger_stock(
    sim: &mw_runtime::World,
    [x, y, z]: [mw_runtime::Coord; 3],
) -> Option<[u32; 4]> {
    let (_, views) = sim.snapshot::<mw_runtime::sites::SiteViews<ChargerView>>()?;
    let at = mw_runtime::BlockPos::new(x, y, z);
    views.get(&at).map(|v| v.stock)
}
/// `pos` 处的机械臂：这一级能不能用预设卡、现在选的配方；那里没有臂为 `None`。
#[cfg(feature = "magic")]
pub fn arm_card(
    sim: &mw_runtime::World,
    [x, y, z]: [mw_runtime::Coord; 3],
) -> Option<(bool, Option<&'static str>)> {
    let (_, views) = sim.snapshot::<mw_runtime::sites::SiteViews<ArmView>>()?;
    let at = mw_runtime::BlockPos::new(x, y, z);
    views.get(&at).map(|v| (v.takes_card(), v.recipe))
}
/// 这种方块是不是注谐机械臂。
#[cfg(feature = "magic")]
pub fn is_arm_block(name: &str) -> bool {
    mw_mod_magic::ARM_BLOCKS.contains(&name)
}
/// 预设卡套用配方时走的站点按钮键。
pub const ARM_CARD_KEY: &str = "arm_card:";
/// 谐工作台的库存和控制件。
#[cfg(feature = "magic")]
pub use mw_mod_magic::net_lab;
/// 魔法站点的出货视图，宿主用它们登记出货盘。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{ArmView, CoreView, ReactorView, ARM_ID, CORE_ID, REACTOR_ID};
/// 谐质网络的工作台要从箱子取料出货，宿主用这些登记。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{NetView as EssenceNetView, STORE_ID as ESSENCE_NET_ID};
/// 谐盾护符在伤害结算前吸收。
#[cfg(feature = "magic")]
pub use mw_mod_magic::{NourishCharm, ShieldCharm};
#[cfg(feature = "vault")]
pub use mw_vault::{vault_ores, ORE_BLOCKS as VAULT_ORE_BLOCKS};
pub use physics::{apply_pack_physics, PackPhysics};
/// 仪式等划出的不刷敌怪区域。
#[cfg(feature = "magic")]
pub use quiet::{bounty_zones, quiet_zones, wet_zones};
pub use registry::{ActorKind, BlockStage, PackContent, PackEntry, PackRegistry};
#[cfg(all(feature = "machine", feature = "powerplant"))]
pub use site_page::add_machine_rows;
#[cfg(feature = "plant")]
#[rustfmt::skip] // 一行一个、按名排序：几条线同时加页面才不会撞在同一行。
pub use site_page::{
    ControlLoop,
    SWITCH_OFF,
    SWITCH_ON,
    add_bench,
    antimatter_dock_page,
    antimatter_page,
    bay_page,
    beam_page,
    compute_page,
    contract_page,
    contract_site_page,
    control_room_page,
    dock_page,
    gap_cell,
    haul_page,
    launch_page,
    lone_page,
    open_door_cell,
    park_page,
    piece_page,
    plant_page,
    rail_page,
    tether_page,
    with_ride,
};
#[cfg(feature = "machine")]
pub use site_page::{dense_works_page, endgame_page, hot_line_page, quantum_page};
#[cfg(feature = "machine")]
pub use site_page::{depot_page, works_page};
#[rustfmt::skip] // 一行一个、按名排序：几条线同时加页面才不会撞在同一行。
pub use site_page::{
    SiteAction,
    SitePage,
    SiteValue,
    describe_site,
    has_site_page,
    parse_draw,
    parse_put,
    parse_take,
    site_action,
};
#[cfg(feature = "powerplant")]
#[rustfmt::skip] // 一行一个、按名排序：几条线同时加页面才不会撞在同一行。
pub use site_page::{
    SCRAM_ALL,
    parse_station_core,
    parse_station_valve,
    part_page,
    station_page,
};
#[cfg(all(feature = "machine", feature = "powerplant"))]
#[rustfmt::skip] // 一行一个、按名排序：几条线同时加页面才不会撞在同一行。
pub use site_page::{
    RadioStation,
    radio_antenna_page,
    radio_console_page,
    radio_terminal_page,
};
#[cfg(feature = "culture")]
pub use sites::LAB_TERMINAL_BLOCK;
#[cfg(feature = "research")]
pub use sites::RESEARCH_BOARD_BLOCK;
pub use sites::{pack_sites, PackSite, PackSites};
/// 生物召唤卵清单与物品登记（单机与独立服务端共用）。
pub mod spawn_eggs;
