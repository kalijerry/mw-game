//! 库网的宿主胶水：一个世界里的盘架与盘、工艺卡、订单、导入导出口和它们的存档域。
//!
//! 单机（`mw-play`）与独立服务端共用本包，规则只写一次；宿主只负责喂世界事件、按游戏时间
//! 推进订单、存取存档域，并决定界面上的名称。本包是编排层（与 `mw-factory-host` 同层）：
//! 订单送料收料要用工厂状态，所以依赖 `mw-factory-host`；不含窗口、网络、图形和玩家背包。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod bulk;
mod cabinets;
mod cards;
mod craft_codec;
pub mod craft_op;
mod disks;
mod external;
mod fluid_bucket;
mod fluid_ports;
mod gear;
mod keep;
mod machine_ports;
mod memory;
mod net;
mod op;
mod op_codec;
mod order;
mod pocket;
mod portable;
mod ports;
pub mod power_bridge;
mod providers;
mod region;
mod remote;
mod remote_page;
mod remote_plan;
mod sides;
mod signal_port;
mod status;
mod stock;
mod supply;
mod suspects;
pub mod tools;
mod web_view;
mod works;

pub use supply::{Depot, SupplyOp};
pub use web_view::WebTerminal;

pub use bulk::BulkView;
pub use cabinets::{slot_items, CABINET_BLOCK};
pub use cards::{
    assembled, card_of, card_of_with, card_stack, read_card, written_card, written_card_with, Cell,
    ItemNames, PatternDraft, PatternError, CARD_ENTRY,
};
pub use craft_op::{
    apply_player_craft_plan, max_vault_craft_batches, plan_vault_craft, VaultCraftConfig,
    VaultCraftError, VaultCraftPlan, MAX_CHAIN_STEPS, MAX_CRAFT_BATCHES, MAX_TOTAL_RUNS,
};
pub use disks::{disk_stack, stack_disk, RackUse, DISK_ENTRY};
pub use external::{box_put, box_stock, box_take};
pub use fluid_bucket::{fluid_bucket_item, EMPTY_BUCKET, FLUID_BUCKETS, FLUID_BUCKET_ML};
pub use fluid_ports::{Tanked, PORT_FLUID_ML};
pub use gear::{BagMove, Carried, DraftNames, GearEnv, GearOp};
pub use keep::MAX_KEEPS;
pub use memory::{Setup, MEMORY_ENTRY, MEMORY_ITEM};
pub use mw_mod_vault::{disk_for, Medium};
pub use mw_rack::{Slot, Tier, Totals};
pub use mw_rack_site::CabinetView;
pub use mw_vault::channels::Verdict;
pub use mw_vault_site::SpatialError;
/// 方块在库网里的身份，客户端画线缆臂时要问。
pub use mw_vault_site::{role_of, Role};
pub use net::VaultNet;
pub use op::{VaultOp, MAX_MOVE_QTY, MAX_ORDER_QTY, VAULT_CURSOR};
pub use order::{OrderState, OrderView, PlanRow, PlanView};
pub use pocket::{
    distance_squared, in_reach_of_point, POCKET_CHARGE, POCKET_ITEM, POCKET_RADIUS, POINT_BLOCK,
};
pub use portable::{
    portable_contents, portable_pour, portable_remove, portable_store, tank_move, tank_now,
    DiskPour, TankNow, PORTABLE_FLUID_ITEM, PORTABLE_ITEM,
};
pub use ports::{
    port_batch, PortUse, UpgradeCard, MAX_POINT_RADIUS, PORT_BATCH, PORT_CARD_SLOTS,
    PORT_CATCH_UP_MS, PORT_PERIOD_MS, RANGE_STEP, SPEED_CARD,
};
pub use providers::{CardView, ProviderView};
pub use region::{
    region_apply, region_plan, region_tier, RegionDone, RegionError, RegionPlan, REGION_ENTRY,
    REGION_PORT,
};
pub use remote::{RemoteLine, RemoteOrder, TerminalView, MAX_LINES};
pub use remote_page::{Named, RemoteCabinet, RemoteCard, RemoteDisk, RemotePage, RemoteProvider};
pub use remote_plan::{PlanAsk, RemotePlan, RemotePlanRow};
pub use signal_port::SIGNAL_BLOCK;
pub use status::{decode_status, encode_status};
pub use stock::DiskUse;
