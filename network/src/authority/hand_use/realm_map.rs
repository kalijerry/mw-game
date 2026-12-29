//! 手持六厅引路图右键：只读列出六座矿厅的解封状态、交付进度、坐标与最近未解封厅方向。
//! 不改世界、不改任务进度、不消耗引路图。

use crate::authority::fishing::Used;
use crate::authority::mainline::block_name_at;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::CommandReceipt;
use anyhow::{Context, Result};
use mw_actions::base::BaseViews;
use mw_coord::{coord, Coord};
use mw_packs::quests::{Progress, Quest, QuestState, Task};
use mw_session::PlayerId;
use mw_world::{ChunkPos, CHUNK_SIZE};
use mw_worldgen::versioning::DEFAULT_PRESET;

pub(super) const ITEM_KEY: &str = "realm_map";
const OVERWORLD: &str = "base:overworld";
const ALTAR_BLOCK: &str = "base:realm_gate_core";
const HALL_COUNT: u8 = 6;

pub(super) fn trial_id(n: u8) -> String {
    format!("machine:realm_trial_{n}")
}

/// 第 `n` 厅（1..=6）的中心坐标，位于 `mw_worldgen::realm::zone` 范围内。
pub(super) fn hall_center(n: u8) -> [Coord; 3] {
    [760 + Coord::from(n) * 16, 25, 8]
}

/// 第 `n` 厅（1..=6）祭坛所在格，与 `quest::realm::has_altar` 一致。
pub(super) fn altar_pos(n: u8) -> [Coord; 3] {
    [760 + Coord::from(n) * 16, 25, 5]
}

/// 判断第 `n` 厅是否存在：区块已加载时看祭坛方块，未加载时按标准地形预设判断。
pub(super) fn hall_available(st: &AuthorityState, n: u8) -> bool {
    match block_name_at(st, altar_pos(n)) {
        Some(name) => name == ALTAR_BLOCK,
        None => st.server.world_info.2 == DEFAULT_PRESET,
    }
}

/// 按主世界约定（`+X` 东、`+Z` 南）量化八向方位；原地返回 `None`。
fn compass_dir(dx: Coord, dz: Coord) -> Option<&'static str> {
    if dx == 0 && dz == 0 {
        return None;
    }
    let ax = i128::from(dx).abs();
    let az = i128::from(dz).abs();
    let dir = if 12 * az <= 5 * ax {
        if dx >= 0 {
            "东"
        } else {
            "西"
        }
    } else if 12 * ax <= 5 * az {
        if dz >= 0 {
            "南"
        } else {
            "北"
        }
    } else {
        match (dx >= 0, dz >= 0) {
            (true, false) => "东北",
            (true, true) => "东南",
            (false, true) => "西南",
            (false, false) => "西北",
        }
    };
    Some(dir)
}

fn format_offset(from: [Coord; 3], to: [Coord; 3]) -> String {
    let dx = to[0] - from[0];
    let dy = to[1] - from[1];
    let dz = to[2] - from[2];
    let vert = if dy < 0 {
        format!("，低于脚下 {} 格", i128::from(dy).abs())
    } else if dy > 0 {
        format!("，高于脚下 {dy} 格")
    } else {
        String::new()
    };
    match compass_dir(dx, dz) {
        Some(dir) => {
            let horiz = (dx as f64).hypot(dz as f64).round() as u64;
            format!("{dir}方约 {horiz} 格{vert}")
        }
        None if dy == 0 => "就在当前位置".to_owned(),
        None if dy < 0 => format!("就在脚下 {} 格", i128::from(dy).abs()),
        None => format!("就在上方 {dy} 格"),
    }
}

pub(super) fn item_label(st: &AuthorityState, key: &str) -> String {
    let reg = st.players.registry();
    reg.id(key)
        .map(|id| reg.get(id).name.as_str())
        .filter(|n| !n.is_empty())
        .unwrap_or(key)
        .to_owned()
}

fn format_requirements(st: &AuthorityState, progress: &Progress, quest: &Quest) -> String {
    let parts: Vec<String> = quest
        .tasks
        .iter()
        .filter_map(|task| match task {
            Task::Submit { item, count } => {
                let names: Vec<String> = item.all().iter().map(|k| item_label(st, k)).collect();
                let have = progress.count(quest, task);
                Some(format!("{} {have}/{count}", names.join("或")))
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

pub(super) fn build_lines(st: &AuthorityState, player: PlayerId, from: [Coord; 3]) -> Vec<String> {
    if st.route.dims.current(player).dim.as_str() != OVERWORLD {
        return vec!["矿厅在主世界地下。请回到主世界后再查看六厅引路图。".to_owned()];
    }
    let available: [bool; 6] = std::array::from_fn(|i| hall_available(st, i as u8 + 1));
    if !available.iter().any(|&ok| ok) {
        return vec![
            "当前世界没有矿厅（非标准地形或旧存档未生成矿厅）。请新建标准地形主世界后再使用六厅引路图。"
                .to_owned(),
        ];
    }
    let (book, progress) = crate::authority::quest::peek_team(st, player);
    let mut done_count = 0u8;
    let mut nearest: Option<(u128, u8, [Coord; 3])> = None;
    let mut hall_lines = Vec::with_capacity(usize::from(HALL_COUNT));
    for n in 1..=HALL_COUNT {
        let id = trial_id(n);
        let Some(quest) = book.quest(&id) else {
            return vec!["当前玩法包未启用六厅试炼任务，无法读取矿厅进度。".to_owned()];
        };
        let done = progress.state(quest) == QuestState::Done;
        if done {
            done_count += 1;
        }
        let center = hall_center(n);
        let exists = available[usize::from(n - 1)];
        if !done && exists {
            let dx = i128::from(center[0]) - i128::from(from[0]);
            let dz = i128::from(center[2]) - i128::from(from[2]);
            let d2 = dx.saturating_mul(dx).saturating_add(dz.saturating_mul(dz)) as u128;
            if nearest.is_none_or(|(best, _, _)| d2 < best) {
                nearest = Some((d2, n, center));
            }
        }
        let status = if done { "已解封" } else { "未解封" };
        let title = quest.title.get("zh");
        let reqs = format_requirements(st, &progress, quest);
        let missing = if exists {
            ""
        } else {
            "（未检测到祭坛）"
        };
        let [x, y, z] = center;
        hall_lines.push(format!(
            "{n}. {title} [{status}] {reqs} ({x},{y},{z}){missing}"
        ));
    }
    let header = match nearest {
        Some((_, n, center)) => format!(
            "六厅进度（已解封 {done_count}/6）：最近未解封第{n}厅，{}",
            format_offset(from, center)
        ),
        None => format!("六厅进度（已解封 {done_count}/6）：六座矿厅已全部解封"),
    };
    let mut lines = Vec::with_capacity(1 + hall_lines.len());
    lines.push(header);
    lines.extend(hall_lines);
    lines
}

/// 主手拿着六厅引路图右键时接手；只读回话，不改世界、不改进度、不扣物品。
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
    let from = views
        .eye(player.0)
        .context("player missing")?
        .map(|v| v.floor() as Coord);
    for line in build_lines(st, player, from) {
        st.online.chat.tell(player, line)?;
    }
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
