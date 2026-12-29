//! 联机放卡窗口的内容换算：供料终端的分组和单台窗口的卡位、说明行。

use mw_net::RemotePage;
use mw_play::VoxelGame;
use mw_ui::{CardGroup, CardRow};

fn group(game: &VoxelGame, g: &mw_net::RemoteProvider) -> CardGroup {
    let amounts = |named: &mw_net::RemoteNamed| {
        named
            .iter()
            .filter_map(|(k, n)| Some((game.items().id(k)?.0, *n)))
            .collect()
    };
    let key = g.block.strip_prefix("base:").unwrap_or(&g.block);
    let name = game.items().id(key).map_or_else(
        || key.to_owned(),
        |id| mw_play::i18n::item_def_name(game.items().get(id)),
    );
    let slots = g
        .cards
        .iter()
        .map(|c| {
            c.as_ref().map(|c| CardRow {
                inputs: amounts(&c.inputs),
                outputs: amounts(&c.outputs),
                fluid_inputs: c.fluid_inputs.clone(),
                fluid_outputs: c.fluid_outputs.clone(),
            })
        })
        .collect();
    CardGroup { name, slots }
}

pub(super) fn groups(game: &VoxelGame, page: &RemotePage) -> Option<Vec<CardGroup>> {
    let RemotePage::Providers(list) = page else {
        return None;
    };
    Some(list.iter().map(|g| group(game, g)).collect())
}

/// 单台窗口的卡位和说明行：现状之后接一句放什么卡、怎么放。
pub(super) fn home(game: &VoxelGame, page: &RemotePage) -> Option<(CardGroup, Vec<String>)> {
    let RemotePage::Provider { group: g, status } = page else {
        return None;
    };
    let hint = if g.block.ends_with("vault_assembler") {
        "ui.provider.hint.asm"
    } else {
        "ui.provider.hint.proc"
    };
    let mut lines = status.clone();
    lines.push(mw_ui::i18n::tr(hint));
    Some((group(game, g), lines))
}
