//! 工程合同的接线模块：在世界里认出合同台、检测台和工地台。
//!
//! - 签约、收货、检测和建造清单归 `mw-contract`，这里只管哪些方块是什么、旁边有什么；
//! - 合同台周围 [`BENCH_REACH`] 格以内的检测台归它（最近的那张先认）；
//! - 工地台周围 [`WATER_REACH`] 格以内有水才算临水；
//! - 货经 [`Depot`] 进出，电由宿主按 [`ContractSite::demands`] 结算后用 [`ContractSite::set_power`] 告知；
//! - 见过的方块写进存档，区块没载入时照常运转。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod events;
mod site;

pub use mw_contract::{
    Board, Book, BookError, Brick, Depot, Kind, LotView, OfficeState, OfficeView, Pos, Sample,
    SiteState, SiteView, Stock,
};
pub use site::{ContractSite, BENCH_POWER, BENCH_REACH, DESK_POWER, WATER_REACH};

/// 游戏自带的合同清单，数据在 `mw-content`。
pub fn builtin_book() -> Result<Book, mw_contract::BookError> {
    Book::parse(&mw_content::CONTRACT_BOOKS)
}

/// 任务书认的计数名：[`ContractSite::take_milestones`] 报的每一项前面加 `contract:`。
pub const SIGNALS: [&str; 66] = [
    "contract:signed",
    "contract:sample",
    "contract:batch",
    "contract:swap",
    "contract:crates",
    "contract:done:spares_steam",
    "contract:done:rail_boiler",
    "contract:done:spares_electric",
    "contract:done:substation",
    "contract:done:spares_info",
    "contract:done:server_hall",
    "contract:done:smart_line",
    "contract:phase:mine_rail:1",
    "contract:phase:mine_rail:2",
    "contract:phase:mine_rail:3",
    "contract:done:mine_rail",
    "contract:phase:harbor:1",
    "contract:phase:harbor:2",
    "contract:phase:harbor:3",
    "contract:done:harbor",
    "contract:phase:remote_station:1",
    "contract:phase:remote_station:2",
    "contract:phase:remote_station:3",
    "contract:done:remote_station",
    "contract:phase:sea_bridge:1",
    "contract:phase:sea_bridge:2",
    "contract:phase:sea_bridge:3",
    "contract:done:sea_bridge",
    "contract:phase:offshore_platform:1",
    "contract:phase:offshore_platform:2",
    "contract:phase:offshore_platform:3",
    "contract:phase:offshore_platform:4",
    "contract:phase:offshore_platform:5",
    "contract:done:offshore_platform",
    "contract:phase:maglev_trunk:1",
    "contract:phase:maglev_trunk:2",
    "contract:phase:maglev_trunk:3",
    "contract:phase:maglev_trunk:4",
    "contract:phase:maglev_trunk:5",
    "contract:done:maglev_trunk",
    "contract:phase:sky_array:1",
    "contract:phase:sky_array:2",
    "contract:phase:sky_array:3",
    "contract:phase:sky_array:4",
    "contract:phase:sky_array:5",
    "contract:done:sky_array",
    "contract:phase:era_steam:1",
    "contract:phase:era_steam:2",
    "contract:done:era_steam",
    "contract:done:era_plan_electric_print",
    "contract:phase:era_electric:1",
    "contract:phase:era_electric:2",
    "contract:phase:era_electric:3",
    "contract:done:era_electric",
    "contract:phase:era_info:1",
    "contract:phase:era_info:2",
    "contract:phase:era_info:3",
    "contract:done:era_info",
    "contract:phase:era_smart:1",
    "contract:phase:era_smart:2",
    "contract:phase:era_smart:3",
    "contract:phase:era_smart:4",
    "contract:done:era_smart",
    "contract:done:era_plan_info_print",
    "contract:done:era_plan_smart_print",
    "contract:done:era_plan_beyond_print",
];

/// 玩法包静态清单。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "contract",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["contract"],
    domains: &["workshop_contract"],
};
