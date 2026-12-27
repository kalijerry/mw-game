//! 按下建成干线的“乘车”按钮后，把按的人送到另一端。货运在工厂线里结，人在这里走。

use crate::authority::command::AuthorityCommand;
use crate::authority::state::AuthorityState;
use mw_session::PlayerId;
use mw_world::BlockPos;

const BUTTON: &str = "contract_ride";

/// 命令成功后调用。落点站不下时人留在原地。
pub(in crate::authority) fn ride_after(
    st: &mut AuthorityState,
    player: PlayerId,
    cmd: &AuthorityCommand,
) {
    let AuthorityCommand::Factory { pos, item, .. } = cmd else {
        return;
    };
    if item.strip_prefix(mw_factory_host::SITE_SPEC) != Some(BUTTON) {
        return;
    }
    let desk = BlockPos::new(pos[0], pos[1], pos[2]);
    let Some(to) = st
        .factory
        .as_ref()
        .and_then(|f| f.state().contract_ride(desk))
    else {
        return;
    };
    let feet = [to.x as f64 + 0.5, to.y as f64 + 1.0, to.z as f64 + 0.5];
    // 去不成就不动，货和票都没有损失，用不着报错。
    let _ = super::arrive(st, player, feet);
}
