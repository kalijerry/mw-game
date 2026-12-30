//! Boss 血条（`/bossbar`）与标题/副标题/动作栏（`/title`）确定性状态规则。
//!
//! 所有时间状态均按游戏刻（ticks）推进，不读取墙钟、不创建线程。

mod bossbar;
mod title;

pub use bossbar::{BossBar, BossBarColor, BossBarRegistry, BossBarStyle, MAX_BOSSBAR_ID_LEN};
pub use title::{TitlePhase, TitleState, TitleTimes, DEFAULT_ACTIONBAR_TICKS};

use std::fmt;

/// Boss 血条与标题状态操作错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HudCmdError(pub String);

impl fmt::Display for HudCmdError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for HudCmdError {}
