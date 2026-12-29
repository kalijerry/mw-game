//! 活塞伸出状态的存档持久化与动画采样记录（单维度一份）。

use super::rules::{MAX_MOTION_LOG, PISTON_DOMAIN};
use anyhow::{anyhow, Result};
use mw_circuit::Cell;
use mw_save::{Reader, StateStore, Writer};
use mw_world::BlockPos;
use std::collections::{BTreeSet, VecDeque};

const VERSION: u8 = 1;

/// 一次已提交的活塞动作记录，用于动画采样与测试核对（不进存档）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::authority) struct PistonMotion {
    pub(in crate::authority) at_ms: u64,
    pub(in crate::authority) origin: Cell,
    pub(in crate::authority) face: usize,
    pub(in crate::authority) extending: bool,
    pub(in crate::authority) moved: usize,
}

/// 单个维度的活塞状态。
#[derive(Clone, Debug, Default)]
pub(in crate::authority) struct PistonHost {
    pub(super) extended: BTreeSet<Cell>,
    pub(super) motions: VecDeque<PistonMotion>,
}

impl PistonHost {
    /// 读取 `authority-pistons` 存档域；不存在时为空，损坏时拒服。
    pub(in crate::authority) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let Some(bytes) = store.read_state(PISTON_DOMAIN)? else {
            return Ok(Self::default());
        };
        let mut r = Reader::new(&bytes);
        let version = r.u8().map_err(|e| anyhow!("{PISTON_DOMAIN}: {e}"))?;
        if version != VERSION {
            return Err(anyhow!("{PISTON_DOMAIN}: 不支持的版本 {version}"));
        }
        let count = r.u32().map_err(|e| anyhow!("{PISTON_DOMAIN}: {e}"))?;
        let mut extended = BTreeSet::new();
        for _ in 0..count {
            let p = r.pos().map_err(|e| anyhow!("{PISTON_DOMAIN}: {e}"))?;
            extended.insert([p.x, p.y, p.z]);
        }
        if !r.is_empty() {
            return Err(anyhow!("{PISTON_DOMAIN}: 多余字节"));
        }
        Ok(Self {
            extended,
            motions: VecDeque::new(),
        })
    }

    /// 写出 `authority-pistons` 存档域；无伸出活塞时删除该域，不增加空域字节。
    pub(in crate::authority) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        if self.extended.is_empty() {
            store.remove_state(PISTON_DOMAIN)?;
            return Ok(());
        }
        let mut w = Writer::new();
        w.u8(VERSION).u32(self.extended.len() as u32);
        for &[x, y, z] in &self.extended {
            w.pos(BlockPos::new(x, y, z));
        }
        store.write_state(PISTON_DOMAIN, &w.finish())?;
        Ok(())
    }

    #[cfg(test)]
    pub(in crate::authority) fn extended(&self) -> &BTreeSet<Cell> {
        &self.extended
    }

    #[cfg(test)]
    pub(in crate::authority) fn motions(&self) -> &VecDeque<PistonMotion> {
        &self.motions
    }

    pub(super) fn record(&mut self, motion: PistonMotion) {
        while self.motions.len() >= MAX_MOTION_LOG {
            self.motions.pop_front();
        }
        self.motions.push_back(motion);
    }
}
