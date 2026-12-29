//! 终局设备的站点接线模块：目前接微粒收集器、分层储能塔与天体解析炉。微粒收集器放下方块即入网，按游戏时间产出星际微粒。
//!
//! 规则在 `mw-endgame` 的 `archive::Collector`，电网适配在 `mw-endgame-grid` 的 [`CollectorUnit`]，
//! 本模块只管它们在世界里的落点：
//!
//! - 收集器方块（`base:particle_collector`）同时是一台没有配方的单格机器（输出缓冲 64 份，
//!   管线与窗口照常用）和一个电网端子：端子是零容量的储能锚点（与大型发电设备的负载口一样），
//!   所以收集器在电网里是一个五档负载，每个收集单元每秒 20 单位（占位值，见 [`UNIT_POWER`]）；
//! - 一格方块一个收集单元：每 300 秒一份微粒，满额拿到电才走进度，断电进度暂停保留；
//! - 产出先记在单元里，由宿主在每次推进之后用 [`EndgameSite::drain`] 搬进该格机器的输出缓冲，
//!   缓冲满了余下的留在单元里，单元里攒到 [`HOLD_MAX`] 份就不再申请电，等取走后接着走；
//! - 存档按方块位置记单元状态（域 `workshop_endgame_site`），区块晚到也能接手；
//!   存档字节先推进到存档时刻，事件之间的进度不丢；
//! - 只依赖游戏时间，不读时钟。
//!
//! 分层储能塔（[`VaultSite`]）：核心 `base:vault_core` 成形（蓝图在 `mw-structure::vault_blueprint`，布局暂定）后，
//! 第一个能量口（按位置排序）经 `Factory::set_site_terminals_for` 登记成电网储能，容量取规则库
//! `mw_endgame::vault_tower::capacity_units(层数)`（每层 4 倍，一至八层），层数从核心往上数、从第 1 层起连续的储能层。
//! 没有用 `mw-endgame-grid::TowerSite`：它直接往电网加储能，而工场的电网端子由 `Factory` 统一管理换线与退役。
//!
//! - 缺稳定器（核心东西南北各一）或存量高于现有层数的容量（拆了层）时，塔停止输入输出、存量按核心位置保留，
//!   读数给出缺失的坐标或还要放出多少单位；补回后接回，存量不变；
//! - 存档按核心位置记存量（域 `workshop_vault_tower`），层数由结构现场数出来；
//! - 只依赖游戏时间，不读时钟。
//!
//! 天体解析炉（[`ResolverSite`]）：结构成形（蓝图在 `mw-structure::resolver_blueprint`，每级一张，布局暂定）后
//! 建一台 `mw-endgame-grid` 的 `ResolverUnit`；四个物料与工质口是普通机器，能量口登记成零容量端子，
//! 功率在能量口间均分。开工要同时备齐样本（等级不高于结构等级）、100,000 毫升轻质工质气体与高温工质出口
//! 80,000 毫升空位；产物出口放不下的留在炉里，出清前不开下一批。样本产出表暂定（[`SAMPLE_YIELDS`]，
//! 各级样本共用）。控制器被拆掉时炉内状态一并丢弃，其余方块缺失时按控制器位置保留（域 `workshop_resolver`）。
//!
//! 催化熔炉（[`CatalystSite`]，域 `workshop_catalyst_forge`）：小型结构成形后，从物品口取锭、从催化液口取催化液，
//! 合金送到物品出口、残液送到残液出口；每个口是单独的机器，各开各的窗口。汇聚阵列（`converge_array`）与再生单元（`regen_units`）已接入，数值暂定。
//!
//! 引力压机（[`GravitySite`]，域 `workshop_gravity_press`）：锚桩成对拉住约束场，功率逐段升高，断场太久就失稳停机。
//!
//! 批量钻机（[`DrillSite`]，域 `workshop_bulk_drill`）放在矿根正上方按成分整批出矿，规则在 `mw-oredist::bulk_drill`。
//!
//! 只依赖底座与规则库：`mw-oredist`、`mw-machine`、`mw-power`、`mw-world`、`mw-structure`、`mw-endgame`、`mw-endgame-grid`，
//! 不引用宿主与别的接线模块。恒星熔炉（熔炼/熔融/等离子舱）、催化熔炉（含汇聚与炉内再生）、
//! 解析炉（分档产出）、储能塔、微粒收集器与跃迁门均以本模块作为生产权威入口；
//! `mw-mod-endgame` 仅保留 `apps/mw-headless` 回放兼容。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod arm_blocks;
mod catalyst;
mod catalyst_client;
mod catalyst_row;
mod catalyst_save;
mod catalyst_smelts;
mod catalyst_watch;
mod client;
mod drill;
mod drill_save;
mod drill_unit;
mod gravity;
mod gravity_charges;
mod gravity_row;
mod gravity_save;
mod resolver;
mod resolver_client;
mod resolver_parts;
mod resolver_row;
mod resolver_save;
mod save;
mod site;
mod star_forge;
mod star_forge_clock;
mod star_forge_ids;
mod star_forge_port;
mod star_forge_row;
mod star_forge_save;
mod star_forge_state;
mod vault;
mod vault_parts;
mod vault_save;
mod vault_signal;
mod view;
mod warp_gate;
mod warp_gate_aids;
mod warp_gate_cargo;
mod warp_gate_client;
mod warp_gate_reading;
mod warp_gate_save;

pub use arm_blocks::{hatch_blocks, terminal_blocks};
pub use catalyst::{CatalystReading, CatalystSite};
pub use catalyst_row::{CatalystIds, CatalystWait, CATALYST_POWER};
pub use catalyst_smelts::{CatalystSmelt, CATALYST_SMELTS};
pub use client::HOLD_MAX;
pub use drill::{DrillSite, Vein, DRILL_BLOCKS, DRILL_POWER};
pub use drill_unit::DRILL_HOLD_MAX;
pub use gravity::{GravityReading, GravitySite, FIELD_BUFFER, GRAVITY_ANCHORS, GRAVITY_PRESS};
pub use gravity_charges::{GravityIds, GRAVITY_CHARGES, GRAVITY_RINGS};
pub use gravity_row::{GravityWait, GRAVITY_POWER_TIER};
pub use mw_endgame::catalyst_milestones::{
    Node, Nodes, BATCH_STEPS, FED_STEPS, FULL_STEPS, NODE_COST,
};
pub use mw_endgame::endgame_cls_reward::{Medal, Medals};
pub use mw_endgame::gravity::{Grade, Phase, Press, Ring, RING_LIFE, STAGES};
pub use mw_endgame::resolver::Blocked;
pub use mw_endgame::warp_gate::commission::{Commission, CHARGE_STAGES};
pub use mw_endgame::warp_gate::ring::{Berth, Ring as GateRing, CHECK_MS, HOIST_MS, MAX_OPEN};
pub use mw_endgame::warp_gate::sector::{
    side_of, Grade as SectorGrade, Sector, SectorKind, SECTOR_COUNT,
};
pub use mw_endgame::warp_gate::supply::next_needed;
pub use mw_endgame::warp_gate::voyage::{contract, Voyage, VOYAGE_LEVELS, VOYAGE_MS};
pub use mw_endgame::warp_gate::{
    Aids, Refusal, Side, WarpGateBlocked, WarpStep, WARP_FUEL_REQUIRED, WARP_POWER_TIER,
};
pub use resolver::{ResolverReading, ResolverSite};
pub use resolver_parts::{
    sample_yields_for_level, yield_multiplier_for_level, ResolverIds, MEDIUM_GAS, MEDIUM_HOT,
    SAMPLE_YIELDS,
};
pub use site::{EndgameSite, COLLECTOR_BLOCK, UNIT_POWER};
pub use star_forge::{StarForgeReading, StarForgeSite};
pub use star_forge_ids::STAR_FORGE_SMELT;
pub use star_forge_ids::{StarForgeIds, BATCH_MS};
pub use vault::{TowerReading, TowerStatus, VaultSite};
pub use vault_parts::VaultParts;
pub use vault_signal::{VaultSignals, VAULT_SIGNAL_PORT};
pub use view::EndgameView;
pub use warp_gate::{FactoryVictory, WarpGateReading, WarpGateSite, WARP_GATE_CORE};
pub use warp_gate_aids::{
    aid_offset, chiller_offset, rail_offsets, GATE_CHILLER, GATE_CRANE, GATE_RAIL, GATE_SURGE_BANK,
};
pub use warp_gate_cargo::WarpGateIds;
pub use warp_gate_client::WarpMilestones;
pub use warp_gate_reading::GateToolMove;

/// 玩法包静态清单，供依赖解析与离线冲突检查使用。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "endgame_site",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["endgame_site"],
    domains: &[
        "workshop_endgame_site",
        "workshop_vault_tower",
        "workshop_resolver",
        "workshop_bulk_drill",
        "workshop_star_forge",
        "workshop_catalyst_forge",
        "workshop_warp_gate",
        "workshop_gravity_press",
    ],
};
