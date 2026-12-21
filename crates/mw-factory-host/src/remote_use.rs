//! 右键远程输电站配对：先点一端，再点另一端；点已配对的站拆开这一对。
//!
//! 第一端只记在 [`Industry`] 里，不存档；联机按工厂日志顺序执行，重放结果一致。
//! 没有地方弹提示，所以状态靠两端是否配上电来看：配好后两端的机器窗口不再报“没有供电”。

use crate::{Industry, UseHandler};
use mw_world::BlockPos;

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.shop.factory.cables.is_remote_station(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let cables = &mut ind.shop.factory;
    if cables.cables.remote_partner(pos).is_some() {
        ind.pending_remote = None;
        return cables.unpair_remote(pos);
    }
    match ind.pending_remote.take() {
        // 再点同一座：取消选择。
        Some(first) if first == pos => true,
        Some(first) if cables.cables.is_remote_station(first) => {
            cables.pair_remote(first, pos).is_ok()
        }
        // 第一端已被拆掉：这一座当作新的第一端。
        _ => {
            ind.pending_remote = Some(pos);
            true
        }
    }
}

impl Industry {
    /// 登记远程站的“使用”：配对与拆对。
    pub fn register_remote_use(&mut self) {
        self.register_use(UseHandler { usable, act });
    }
}
