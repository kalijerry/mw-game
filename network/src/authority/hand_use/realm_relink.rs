//! 手持门路重连器（`plot_door_relink`）：右键列出六厅并打开选厅窗口，
//! 点击已解封矿厅传送至走廊中央（`x=776+16(n-1)`、脚下 `y=25`、`z=8`），
//! 潜行右键返回上次出发点。不消耗物品，冷却 5 分钟（游戏时间）。

use super::realm_map::{hall_available, hall_center, trial_id};
pub(in crate::authority) use super::realm_relink_save::RelinkHost;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::fishing::Used;
use crate::authority::presence::arrive_exact;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_actions::base::BaseViews;
use mw_coord::{coord, Coord};
use mw_packs::quests::QuestState;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 物品键名（保留存档键）。
pub(super) const ITEM_KEY: &str = "plot_door_relink";
/// 意图命令系统名。
pub(in crate::authority) const SYSTEM: &str = "realm_relink";
/// 通知桌面端打开选厅窗口的私有系统消息前缀。
pub(super) const UI_PREFIX: &str = "realm_relink_ui:";
const OVERWORLD: &str = "base:overworld";
const HALL_COUNT: u8 = 6;

fn format_cooldown(left_ms: u64) -> String {
    let secs = left_ms.div_ceil(1000);
    if secs >= 60 {
        format!("{} 分 {} 秒", secs / 60, secs % 60)
    } else {
        format!("{secs} 秒")
    }
}

fn clean_title(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if matches!(c, ':' | ';' | '|') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

fn holding_relink(st: &AuthorityState, player: PlayerId) -> bool {
    st.players
        .core(player)
        .and_then(|c| c.active().held())
        .is_some_and(|s| st.players.registry().get(s.item).key == ITEM_KEY)
}

fn common_check(st: &AuthorityState, player: PlayerId) -> std::result::Result<(), String> {
    if !holding_relink(st, player) {
        return Err("请先手持门路重连器再操作。".to_owned());
    }
    if st.route.dims.current(player).dim.as_str() != OVERWORLD {
        return Err("门路重连器只能在主世界使用，请先回到主世界。".to_owned());
    }
    if st.wildlife.ride_of(player.0).is_some() {
        return Err("乘坐载具时不能使用门路重连器，请先下车或下船后再试。".to_owned());
    }
    Ok(())
}

/// 生成供客户端打开六厅选择窗口的协议文本。
pub(super) fn build_ui_payload(st: &AuthorityState, player: PlayerId) -> Option<String> {
    let (book, progress) = crate::authority::quest::peek_team(st, player);
    let left_secs = st
        .tools
        .relink
        .cooldown_left_ms(player.0, st.world.now_ms())
        .div_ceil(1000);
    let has_back = u8::from(st.tools.relink.back(player.0).is_some());
    let mut parts = Vec::with_capacity(usize::from(HALL_COUNT));
    for n in 1..=HALL_COUNT {
        let quest = book.quest(&trial_id(n))?;
        let done = u8::from(progress.state(quest) == QuestState::Done);
        let avail = u8::from(hall_available(st, n));
        let [x, y, z] = hall_center(n);
        let title = clean_title(quest.title.get("zh"));
        parts.push(format!("{n}|{done}|{avail}|{x}|{y}|{z}|{title}"));
    }
    Some(format!(
        "{UI_PREFIX}{left_secs}:{has_back}:{}",
        parts.join(";")
    ))
}

/// 执行门路重连器的传送意图（`go <1..=6>` 或 `return`）。返回玩家可见的中文提示。
pub(super) fn execute(
    st: &mut AuthorityState,
    player: PlayerId,
    verb: &str,
    arg: &str,
) -> std::result::Result<String, String> {
    common_check(st, player)?;
    let now = st.world.now_ms();
    let left = st.tools.relink.cooldown_left_ms(player.0, now);
    if left > 0 {
        return Err(format!(
            "门路重连器冷却中，还剩 {} 后可再次使用。",
            format_cooldown(left)
        ));
    }
    match verb {
        "go" => execute_go(st, player, arg, now),
        "return" => execute_return(st, player, now),
        _ => Err("门路重连器操作无效，请右键重连器重新选择。".to_owned()),
    }
}

fn execute_go(
    st: &mut AuthorityState,
    player: PlayerId,
    arg: &str,
    now: u64,
) -> std::result::Result<String, String> {
    let n: u8 = arg
        .trim()
        .parse()
        .ok()
        .filter(|&v| (1..=HALL_COUNT).contains(&v))
        .ok_or_else(|| "请选择第 1 至第 6 厅中的一座矿厅。".to_owned())?;
    let (done, title) = {
        let (book, progress) = crate::authority::quest::peek_team(st, player);
        let quest = book
            .quest(&trial_id(n))
            .ok_or_else(|| "当前玩法包未启用六厅试炼任务，无法使用门路重连器。".to_owned())?;
        (
            progress.state(quest) == QuestState::Done,
            quest.title.get("zh").to_owned(),
        )
    };
    let [x, y, z] = hall_center(n);
    if !done {
        return Err(format!(
            "第{n}厅「{title}」尚未解封，请先前往 ({x},{y},{z}) 完成试炼交付。"
        ));
    }
    if !hall_available(st, n) {
        return Err(format!(
            "未检测到第{n}厅祭坛（非标准地形或旧存档），无法传送。"
        ));
    }
    let from = st
        .player_feet(player)
        .map(|p| p.map(|v| v.floor() as Coord))
        .ok_or_else(|| "尚未确认当前位置，请稍后再试。".to_owned())?;
    let target = [x as f64 + 0.5, y as f64, z as f64 + 0.5];
    match arrive_exact(st, player, target) {
        Ok(()) => {}
        Err("unauthorized") => return Err("无权进入目标矿厅区域，无法传送。".to_owned()),
        Err(_) => {
            return Err(format!(
                "第{n}厅落点 ({x},{y},{z}) 被方块堵住或区块未加载，请先清理该位置后再试。"
            ));
        }
    }
    if !hall_available(st, n) {
        let back_feet = [from[0] as f64 + 0.5, from[1] as f64, from[2] as f64 + 0.5];
        let _ = crate::authority::presence::arrive(st, player, back_feet);
        return Err(format!(
            "未检测到第{n}厅祭坛（非标准地形或旧存档），已取消传送。"
        ));
    }
    st.tools.relink.record_go(player.0, from, now);
    Ok(format!(
        "已传送至第{n}厅「{title}」({x},{y},{z})；潜行右键返回出发点 ({},{},{})，冷却 5 分钟。",
        from[0], from[1], from[2]
    ))
}

fn execute_return(
    st: &mut AuthorityState,
    player: PlayerId,
    now: u64,
) -> std::result::Result<String, String> {
    let Some([bx, by, bz]) = st.tools.relink.back(player.0) else {
        return Err("还没有记录出发点，请先右键门路重连器传送到已解封矿厅。".to_owned());
    };
    let target = [bx as f64 + 0.5, by as f64, bz as f64 + 0.5];
    match arrive_exact(st, player, target) {
        Ok(()) => {}
        Err("unauthorized") => return Err("无权进入上次出发区域，无法返回。".to_owned()),
        Err(_) => {
            return Err(format!(
                "上次出发点 ({bx},{by},{bz}) 被方块堵住或区块未加载，请先清理或步行返回；出发点已保留。"
            ));
        }
    }
    st.tools.relink.record_return(player.0, now);
    Ok(format!("已返回上次出发点 ({bx},{by},{bz})，冷却 5 分钟。"))
}

/// 意图入口：私有通知具体结果并提交空回执（不产生全局广播或重复拒绝弹窗）。
pub(in crate::authority) fn run_intent(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, _digest) = who;
    let AuthorityCommand::Intent { verb, arg, .. } = cmd else {
        return Err(anyhow!("not a realm_relink intent"));
    };
    st.ensure_player(player, ticket, now)?;
    let msg = match execute(st, player, verb, arg) {
        Ok(ok) | Err(ok) => ok,
    };
    let _ = st.online.chat.tell(player, msg);
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: 0,
        placements: 0,
    };
    let saved = st
        .online
        .sessions
        .commit(player, op, receipt.encode().to_vec())
        .map_err(|_| anyhow!("session commit failed"));
    st.online.sessions.disconnected(player, now);
    saved?;
    Ok(receipt)
}

/// 主手拿着门路重连器右键时接手；潜行直接返回出发点，不潜行弹出六厅选择窗口。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [Coord; 3],
) -> Result<Option<Used>> {
    let core = views.player.core(player.0).context("player missing")?;
    let holding = core
        .active()
        .held()
        .is_some_and(|s| views.player.registry().get(s.item).key == ITEM_KEY);
    if !holding {
        return Ok(None);
    }
    let notice = if views.player.crouching(player.0) {
        match execute(st, player, "return", "") {
            Ok(ok) | Err(ok) => ok,
        }
    } else if let Err(why) = common_check(st, player) {
        why
    } else {
        build_ui_payload(st, player)
            .unwrap_or_else(|| "当前玩法包未启用六厅试炼任务，无法读取矿厅进度。".to_owned())
    };
    st.online.chat.tell(player, notice)?;
    let [x, y, z] = pos.map(|v| v.div_euclid(coord(CHUNK_SIZE)));
    let (revision, t) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    Ok(Some(Used::Quiet(CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision,
        placements: t.placements,
    })))
}
