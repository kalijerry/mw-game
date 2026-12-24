//! 联机操作追踪：一次操作从按键到画面生效的每一步时刻。
//!
//! 每条 [`Event`] 带两个编号：`trace` 是本机给这次操作的贯穿编号，`op` 是线上操作号。
//! 服务端那边按（玩家，`op`）对上同一次操作。事件记在固定大小的环形缓冲 [`OpLog`] 里，
//! 文件格式见 [`encode`]，按操作归并见 [`summarize`]，给 AI 读的文本见 [`text`]。
//!
//! ```
//! use mw_optrace::{Action, Event, Kind, OpLog};
//! let log = OpLog::new(64);
//! log.record(Event::new(Kind::Queued, 1, Action::Attack));
//! // 没打开编译特性 `record` 时什么也没记下。
//! assert_eq!(log.events().len(), usize::from(mw_optrace::AVAILABLE));
//! ```
//!
//! - 没打开 `record` 时打点编译为空；打开后可用 [`OpLog::set_enabled`] 关掉，关着不分配内存。
//! - 时间是本进程内的墙钟，只用于诊断，规则代码不得读取。

#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod breakdown;
pub mod bundle;
pub mod chunks;
mod chunks_codec;
mod chunks_text;
mod codec;
mod event;
pub mod history;
mod history_codec;
mod history_text;
mod log;
mod server;
mod server_text;
mod summary;
pub mod text;
mod timeline;

pub use breakdown::{breakdown, STEPS};
pub use codec::{decode, encode, encode_with_server, Capture, DecodeError, RECORD_BYTES, VERSION};
pub use event::{Action, Event, Kind, Outcome, Reject};
pub use log::{Button, OpLog, AVAILABLE, DEFAULT_CAPACITY, PRESS_FRESH_US};
pub use server::{decode_server, encode_server, server_offset, ServerOp, SERVER_RECORD_BYTES};
pub use summary::{clock_offset, round_trip, summarize, ClockSample, OpSummary};
pub use timeline::{action_name, report, Query, RULES};
