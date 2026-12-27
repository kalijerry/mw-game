//! 万象仪只认服务端记的背包：带着才给飞行上限、免摔和不掉饱食。
use crate::authority::state::AuthorityState;
use mw_session::PlayerId;

impl AuthorityState {
    /// 这名玩家此刻用着的背包里有没有万象仪。
    pub(in crate::authority) fn omni_carried(&self, id: PlayerId) -> bool {
        let Some(item) = self.players.registry().id(mw_omni::ITEM) else {
            return false;
        };
        let core = self.players.state.core(id.0);
        core.is_some_and(|c| c.active().inv.count(item) > 0)
    }
}
