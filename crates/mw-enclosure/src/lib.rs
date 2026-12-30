//! 封闭空间成形检测：玩家自由围合，没有固定蓝图。
//!
//! 本库只回答四件事：从某个内部点出发是否围合完整、内部由哪些格组成、缺口在哪、
//! 边界摘要是什么。洁净度、条件、定级与嵌套层数由上一层决定。
//!
//! - 检测只读 [`mw_world::BlockAccess`]，哪些方块算墙、门由调用方的分类函数给出。
//! - 内部按列保存竖直游程 [`Interior`]；洪泛按游程推进，每段都要求顶和底封住。
//! - [`Scan`] 可分步推进，预算按查看的格数计，不看墙钟。
//! - [`Rooms`] 跟踪多个空间，只重检被改动碰到的那一间。成形过的空间有一部分区块不在场时，
//!   那部分按上次的样子算，在场的照实检测；区块回来后自动核对。
#![warn(missing_docs)]

mod circuit_routes;
mod diag_codec;
mod diag_codec_io;
mod diag_codec_tags;
mod diag_codec_types;
mod gaps;
mod interior;
mod recall;
mod scan;
mod self_check;
mod self_check_types;
mod shell;
mod stability;
mod tracker;

pub use circuit_routes::{
    recommend_routes, route_comparison_table, route_meta, CircuitRouteKind, CircuitRouteMeta,
    CIRCUIT_ROUTES,
};
pub use diag_codec::{
    decode_diag_snapshot, encode_diag_snapshot, CleanroomDiagSnapshot, DiagCodecError,
    DiagHintRecord, DiagPollutionRecord, DIAG_CODEC_MAGIC, DIAG_CODEC_MAX_BYTES,
    DIAG_CODEC_VERSION, DIAG_MAX_COORDS, DIAG_MAX_HINTS, DIAG_MAX_POLLUTION, DIAG_MAX_TEXT_BYTES,
};
pub use gaps::MAX_GAPS;
pub use interior::{Interior, Run};
pub use scan::{check, Formed, Partition, Scan, Verdict};
pub use self_check::{
    inspect_cleanroom, CleanroomParams, CleanroomReport, CleanroomStatus, PollutionKind,
    PollutionSource, RepairAction, RepairHint, LOW_FILTER_WARN_PCT, OPEN_DOOR_PENALTY_PCT,
};
pub use shell::{digest, Limits, Shell, NEAR};
pub use stability::{
    Disturbance, StabilityConfig, StabilityPhase, StabilitySnapshot, StabilityState,
    MAX_CLEANLINESS_MILLI,
};
pub use tracker::{Room, RoomId, Rooms};
