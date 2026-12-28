//! 服务端的布局预设卡右键。记卡改背包；套用走和页面按钮一样的记日志路径。
//! 卡上记什么、点了该做什么在 `mw_sandbox::layout_card`，与单机同一份。

use super::wand::{commit_edit, quiet};
use crate::authority::fishing::Used;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim, Sight};
use mw_coord::Coord;
use mw_sandbox::layout_card::{self, CardUse};
use mw_session::PlayerId;

/// 手持预设卡点机械臂时接手；其余返回 `None`。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let active = views
        .player
        .core(player.0)
        .context("player missing")?
        .active();
    let reg = views.player.registry();
    if !active
        .held()
        .is_some_and(|s| layout_card::is_card(&reg.get(s.item).key))
    {
        return Ok(None);
    }
    let Some((takes, recipe)) = st.factory.as_ref().and_then(|f| f.arm_card(pos)) else {
        return Ok(None);
    };
    let eye = views.eye(player.0).context("player missing")?;
    check_aim(eye, pos, Sight::Block, &|p| {
        p == pos || views.terrain.solid(p)
    })
    .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let used = takes
        .then(|| layout_card::use_card(reg, &active.inv, active.selected, recipe))
        .flatten();
    let (note, edit) = match used {
        None => ("一级臂用不了预设卡。".to_owned(), None),
        Some(CardUse::Nothing) => ("臂上还没选配方，没东西可记。".to_owned(), None),
        Some(CardUse::Save(edit, _)) => ("配方记到卡上了。".to_owned(), Some(edit)),
        Some(CardUse::Clear(edit)) => ("卡擦干净了。".to_owned(), Some(edit)),
        Some(CardUse::Load(id)) => {
            let msg = match st.load_card(player, pos, &id) {
                Ok(()) => "卡上的配方套给臂了。",
                Err(_) => "这台臂套不了卡上的配方。",
            };
            (msg.to_owned(), None)
        }
    };
    st.online.chat.tell(player, note)?;
    match edit {
        Some(edit) => commit_edit(views, player, &active.inv, edit, pos).map(Some),
        None => quiet(st, pos).map(Some),
    }
}
