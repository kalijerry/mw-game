//! 游戏层（`mw-play`）和会话层（`mw-net`）之间的换算。桌面端与对照测试共用同一份，
//! 两个库本身互不依赖。
//! `headless` 特性另带一个不开窗口接进程内服务的会话（[`Headless`]）和逐拍推进的
//! 测试台架（[`Stepper`]）。
#![deny(missing_docs)]

#[cfg(feature = "headless")]
pub mod bench;
mod command;
mod drops;
mod edit;
#[cfg(feature = "headless")]
mod headless;
mod lost;
mod scene;
#[cfg(feature = "headless")]
mod stepper;
mod window;
mod world;

pub use command::session_cmd;
pub use edit::{edit_cmd, send_edit};
#[cfg(feature = "headless")]
pub use headless::{CustomPacks, Died, Headless, Outcome, VaultReply};
pub use lost::fail_on_lost_ops;
/// 进程内布景，只给开发工具用（[`Headless::stage`]）。
#[cfg(feature = "headless")]
pub use mw_network::authority::Scene;
/// 服务端肯开放的最大范围（水平、上下，区块）。
pub use mw_network::authority::MAX_OWNER_VIEW;
pub use scene::{remote_actor, scene_drop};
#[cfg(feature = "headless")]
pub use stepper::Stepper;
pub use window::chain::{
    chain_action, chain_authority_cmd, chain_from_ui_action, chain_remote_cmd,
};
pub use window::fill::{fill_action, fill_authority_cmd, fill_from_ui_action, fill_remote_cmd};
pub use window::{translate, translate_each, window_cmd, Window};
pub use world::{apply_world, correct, note_edits, Applied};
