//! 一个维度的信号电路句柄。推进规则在 `mw-circuit`；本端的活动维度不在这里推进，
//! 联机时整套电路在服务端运行。
//!
//! 此处仅保留活动维度的 `Site`，供尚未删除的玩法包回调取用。

use mw_circuit::Site;

/// 一个维度的信号电路。
#[derive(Default)]
pub(crate) struct Circuits {
    site: Site,
}

impl Circuits {
    pub(crate) fn site_mut(&mut self) -> &mut Site {
        &mut self.site
    }
}
