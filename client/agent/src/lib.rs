//! 无窗口代理宿主：不开窗口与图形设备，按固定步长推进 `mw-play` 一局游戏，
//! 通过 JSON 命令协议（标准输入输出脚本回放或遥测探针扩展）供自动化与 AI 代理驱动。
#![warn(missing_docs)]

pub mod action;
pub mod args;
pub mod command;
pub mod dispatch;
pub mod ego_state;
pub mod events;
pub mod goto;
mod host;
mod host_command;
mod host_session;
pub mod input;
pub mod profile;
pub mod query;
mod remote;
pub mod remote_args;
pub mod replay;
pub mod scene_tools;
pub mod schemas;
pub mod session;
pub mod window;

pub use args::{Args, PackMode};
pub use dispatch::handle;
pub use host::FRAME as HOST_FRAME_INTERVAL;
pub use mw_playtest::{AgentProfile, EgocentricState, McpRole, ReplayFrame, ToolPolicy};
pub use remote_args::{ClockMode, NetTransport, RemoteArgs};
pub use replay::{ReplayRecorder, DT_MS};
pub use schemas::{tool_schemas, tool_schemas_for};
pub use session::{OpenOptions, Session, DT};
pub use window::OpenWindow;
