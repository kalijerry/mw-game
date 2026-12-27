//! 控制室面板：一键按顺序开停周围装了过程调节器的机器。
//!
//! 范围内的调节回路按离面板从近到远排序。开车由近及远、停车由远及近，每隔 [`STEP_MS`]
//! 动一台，所以摆放位置就是开停顺序。没装调节器的机器不归面板管。
//! 只存“开还是停”；读档后直接停在目标状态，不重放过程。

use crate::block_spots::BlockSpots;
use crate::{Industry, UseHandler};
use mw_mod_factory::PANEL_NOTICES;
use mw_world::{BlockPos, BlockRegistry, Coord, World, WorldEvent};
use std::collections::{BTreeMap, BTreeSet};

const BLOCK: &str = "base:control_room_panel";
/// 管多远：三个方向各这么多格以内。
const RANGE: u64 = 32;
/// 相邻两台开停的间隔（游戏时间）。
const STEP_MS: u64 = 2_000;
/// 一条存档记录：三个坐标。只记停着的面板。
const RECORD: usize = 24;

#[derive(Clone, Copy, Default)]
struct Panel {
    stopped: bool,
    /// 这次开停从什么时候起；`None` 表示已经做完。
    since: Option<u64>,
}

#[derive(Default)]
pub(crate) struct Panels {
    spots: BlockSpots,
    states: BTreeMap<BlockPos, Panel>,
}

/// 范围内的回路到面板的距离；超出范围是 `None`。
fn distance(panel: BlockPos, at: BlockPos) -> Option<u64> {
    let d = [
        panel.x.abs_diff(at.x),
        panel.y.abs_diff(at.y),
        panel.z.abs_diff(at.z),
    ];
    d.iter().all(|&v| v <= RANGE).then(|| d.iter().sum())
}

impl Panels {
    pub(crate) fn bind(&mut self, blocks: &dyn BlockRegistry) {
        self.spots = BlockSpots::new(blocks.lookup(BLOCK).into_iter().collect());
    }

    pub(crate) fn note(&mut self, world: &World, events: &[WorldEvent]) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, new, .. } = *event {
                if !self.spots.is_kind(new) {
                    self.states.remove(&pos);
                }
            }
        }
        self.spots.apply(world, events);
    }

    /// `loops` 是（调节器位置，它管的机器编号）。返回这一刻该停着的机器。
    pub(crate) fn held(&self, loops: &[(BlockPos, usize)], now_ms: u64) -> BTreeSet<usize> {
        let mut held = BTreeSet::new();
        for (&panel, state) in &self.states {
            let mut near: Vec<_> = loops
                .iter()
                .filter_map(|&(dial, machine)| Some((distance(panel, dial)?, dial, machine)))
                .collect();
            near.sort_unstable();
            // 一台机器贴着几个调节器时只按最近的那个排一次。
            let mut seen = BTreeSet::new();
            near.retain(|n| seen.insert(n.2));
            let count = near.len() as u64;
            for (i, (.., machine)) in near.into_iter().enumerate() {
                let turn = if state.stopped {
                    count - 1 - i as u64
                } else {
                    i as u64
                };
                let done = state.since.is_none_or(|t| now_ms >= t + turn * STEP_MS);
                if state.stopped == done {
                    held.insert(machine);
                }
            }
        }
        held
    }

    fn toggle(&mut self, panel: BlockPos, now_ms: u64) -> bool {
        let state = self.states.entry(panel).or_default();
        state.stopped = !state.stopped;
        state.since = Some(now_ms);
        state.stopped
    }

    pub(crate) fn save(&self) -> Vec<u8> {
        let stopped = self.states.iter().filter(|(_, s)| s.stopped);
        let mut out = Vec::new();
        for (pos, _) in stopped {
            for c in [pos.x, pos.y, pos.z] {
                out.extend_from_slice(&c.to_le_bytes());
            }
        }
        out
    }

    pub(crate) fn load(&mut self, bytes: &[u8]) -> Result<(), String> {
        if bytes.len() % RECORD != 0 {
            return Err("长度不对".to_string());
        }
        self.states = bytes
            .chunks_exact(RECORD)
            .map(|r| {
                let at = |i: usize| {
                    let mut b = [0; 8];
                    b.copy_from_slice(&r[i * 8..i * 8 + 8]);
                    Coord::from_le_bytes(b)
                };
                let panel = Panel {
                    stopped: true,
                    since: None,
                };
                (BlockPos::new(at(0), at(1), at(2)), panel)
            })
            .collect();
        Ok(())
    }
}

fn usable(ind: &Industry, pos: BlockPos) -> bool {
    ind.panels.spots.contains(pos)
}

fn act(ind: &mut Industry, pos: BlockPos) -> bool {
    let now = ind.now_ms();
    let stopped = ind.panels.toggle(pos, now);
    ind.set_notice(PANEL_NOTICES[usize::from(stopped)]);
    true
}

/// 右键控制室面板切换开车和停车。
pub(crate) const HANDLER: UseHandler = UseHandler { usable, act };
