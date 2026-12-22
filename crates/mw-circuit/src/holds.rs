//! 按钮与压力板的回弹：只记“哪几格正按着”，时间由宿主给游戏毫秒。
//!
//! 不存档。读档后仍停在按下状态的按钮右键一次即弹起，压力板踩上再走开即复位。

use crate::names::{BUTTON, BUTTON_ON, PLATE, PLATE_ON};
use crate::settle::Write;
use mw_world::BlockPos;
use std::collections::{BTreeMap, BTreeSet};

/// 按钮按下后保持的游戏毫秒数（暂定值）。
pub const BUTTON_MS: u64 = 1000;

/// 正按着的按钮与压力板。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Holds {
    buttons: BTreeMap<[i32; 3], u64>,
    plates: BTreeSet<[i32; 3]>,
}

impl Holds {
    /// `at` 处的按钮在 `now_ms` 被按下。
    pub fn press(&mut self, at: BlockPos, now_ms: u64) {
        self.buttons
            .insert([at.x, at.y, at.z], now_ms.saturating_add(BUTTON_MS));
    }

    /// 是否没有任何待回弹的格子。
    pub fn is_empty(&self) -> bool {
        self.buttons.is_empty() && self.plates.is_empty()
    }

    /// 推进到 `now_ms`。`feet` 是站在世界里的各个身体脚下所在的格子。
    /// 返回要换名的格子（到时弹起的按钮、刚踩住或刚松开的压力板），写完后照常调用 `settle`。
    pub fn step(
        &mut self,
        read: &dyn Fn(BlockPos) -> Option<String>,
        feet: &[BlockPos],
        now_ms: u64,
    ) -> Vec<Write> {
        let mut writes = Vec::new();
        let due: Vec<_> = self
            .buttons
            .iter()
            .filter(|(_, &t)| t <= now_ms)
            .map(|(&p, _)| p)
            .collect();
        for p in due {
            self.buttons.remove(&p);
            let at = BlockPos::new(p[0], p[1], p[2]);
            if read(at).as_deref() == Some(BUTTON_ON) {
                writes.push((at, BUTTON));
            }
        }
        let mut stood = BTreeSet::new();
        for &at in feet {
            let name = read(at);
            let name = name.as_deref();
            if !matches!(name, Some(PLATE | PLATE_ON)) {
                continue;
            }
            stood.insert([at.x, at.y, at.z]);
            if name == Some(PLATE) && !writes.contains(&(at, PLATE_ON)) {
                writes.push((at, PLATE_ON));
            }
        }
        for p in self.plates.difference(&stood) {
            let at = BlockPos::new(p[0], p[1], p[2]);
            if read(at).as_deref() == Some(PLATE_ON) {
                writes.push((at, PLATE));
            }
        }
        self.plates = stood;
        writes
    }
}
