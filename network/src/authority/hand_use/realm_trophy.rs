//! 右键已摆下的六厅纪念台：只读显示厅名、队伍解封时刻（游戏时间）和该试炼的交付物品与数量。
//! 未解封时也能摆放，右键提示“这个厅还没解封”。不改世界、不改任务进度、不消耗物品。

use crate::authority::fishing::Used;
use crate::authority::hand_use::realm_map::{hall_center, item_label, trial_id};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_actions::reach::{check_aim_within, terrain_sight, Sight};
use mw_coord::Coord;
use mw_packs::quests::{Quest, QuestState, Task};
use mw_packs::realm_trophy::hall_of_block;
use mw_session::PlayerId;
use mw_world::BlockPos;

fn hall_title(quest: &Quest) -> &str {
    let raw = quest.title.get("zh");
    raw.strip_suffix("试炼").unwrap_or(raw)
}

fn format_game_time(ms: u64) -> String {
    let total_secs = ms / 1000;
    let hours = total_secs / 3600;
    let mins = (total_secs % 3600) / 60;
    let secs = total_secs % 60;
    if hours > 0 {
        format!("{hours} 时 {mins:02} 分 {secs:02} 秒")
    } else {
        format!("{mins} 分 {secs:02} 秒")
    }
}

fn format_trial_items(st: &AuthorityState, quest: &Quest) -> String {
    let parts: Vec<String> = quest
        .tasks
        .iter()
        .filter_map(|task| match task {
            Task::Submit { item, count } => {
                let names: Vec<String> = item.all().iter().map(|k| item_label(st, k)).collect();
                Some(format!("{} ×{count}", names.join("或")))
            }
            _ => None,
        })
        .collect();
    if parts.is_empty() {
        "无交付要求".to_owned()
    } else {
        parts.join("、")
    }
}

/// 生成右键第 `n` 厅（`1..=6`）纪念台时私下回复给玩家的行。
pub(super) fn build_lines(st: &AuthorityState, player: PlayerId, n: u8) -> Vec<String> {
    let id = trial_id(n);
    let (book, progress) = crate::authority::quest::peek_team(st, player);
    let Some(quest) = book.quest(&id) else {
        return vec!["当前玩法包未启用六厅试炼任务，无法读取解封记录。".to_owned()];
    };
    let hall = hall_title(quest);
    let Some(done_ms) = (progress.state(quest) == QuestState::Done)
        .then(|| progress.done_at(&id))
        .flatten()
    else {
        let [x, y, z] = hall_center(n);
        return vec![format!(
            "{hall}：这个厅还没解封，请前往 ({x},{y},{z}) 完成试炼。"
        )];
    };
    vec![
        format!("{hall}（已解封）"),
        format!("解封时刻：{}（游戏时间）", format_game_time(done_ms)),
        format!("试炼交付：{}", format_trial_items(st, quest)),
    ]
}

/// 对着已摆下的六厅纪念台右键时接手；只读回话，不改世界或背包。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let Some(n) = views
        .terrain
        .block(pos)
        .and_then(|b| st.catalog.block_names.get(b.0 as usize))
        .and_then(|name| hall_of_block(name))
    else {
        return Ok(None);
    };
    let eye = views.eye(player.0).context("player missing")?;
    let aim = [pos];
    let boxes = terrain_sight(views.terrain, &aim);
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    for line in build_lines(st, player, n) {
        st.online.chat.tell(player, line)?;
    }
    let chunk = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk,
        revision,
        placements: t.placements,
    })))
}
