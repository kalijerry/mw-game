//! `Attack` 打在工作犬身上：只让它倒下一阵，不结算伤害、掉落和武器磨损。

use super::attack::about;
use super::reach::{reached, too_far};
use crate::authority::command::CommandReceipt;
use crate::authority::state::AuthorityState;
use crate::authority::RefuseRule;
use anyhow::{bail, Context, Result};
use mw_mod_combat::host::HOUND_KIND;
use mw_session::PlayerId;
use mw_world::{ChunkPos, Coord};

pub(super) fn strike_hound(
    st: &mut AuthorityState,
    player: PlayerId,
    feet: [f64; 3],
    actor_id: u64,
    seen: Option<[Coord; 3]>,
) -> Result<CommandReceipt> {
    let hound = st
        .wildlife
        .active_of(HOUND_KIND)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .ok_or_else(|| about(RefuseRule::TargetGone, actor_id))?;
    let now = st.world.now_ms();
    let combat = st.combat.as_mut().context("combat")?;
    if !reached(combat, feet, actor_id, hound.pos_mm, seen) {
        bail!(too_far(feet, hound.pos_mm));
    }
    if !combat.host.hurt_hound(now, actor_id) {
        bail!("attack had no effect");
    }
    st.wildlife.mark_hurt(actor_id);
    st.wildlife.mark_down(actor_id);
    let _ = st
        .online
        .chat
        .tell(player, "工作犬倒下了，一分钟后恢复".to_owned());
    Ok(CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: st.combat.as_ref().context("combat")?.host.view().kills,
        placements: 0,
    })
}
