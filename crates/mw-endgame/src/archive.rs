//! 致密压缩、致密核图鉴与微粒收集器（终局 05）。
//!
//! 压缩机每 10 毫秒最多吸收 1 份材料（每秒 100 份），多种材料同时到达时按材料表顺序
//! 轮流吸收。每种材料单独记进度，切换输入不清零。轮转位置与当前时段已走的毫秒数
//! 一起存档，读档不会重发已产出的致密核。

use crate::Key;
use std::collections::BTreeMap;

/// 每份吸收所占的毫秒数。
pub const SLOT_MS: u32 = 10;
/// 微粒收集器每份的毫秒数。
pub const PARTICLE_MS: u64 = 300_000;

/// 压缩机的一种待压材料及其致密核参数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Material {
    /// 材料物品键。
    pub key: Key,
    /// 压成一颗致密核所需份数。
    pub target: u64,
    /// 所属材料族，图鉴按族点亮。
    pub family: u16,
}

/// 一颗致密核产出的时刻与来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreMade {
    /// 产出的致密核对应的材料键。
    pub material: Key,
    /// 产出时刻，毫秒。
    pub at_ms: u64,
}

/// 可存档的压缩机状态。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct CompressorSaved {
    /// 各材料已吸收的份数，与材料表同序。
    pub progress: Vec<u64>,
    /// 下一个先尝试的材料序号。
    pub cursor: usize,
    /// 当前 10 毫秒时段已走的毫秒数。
    pub slot_ms: u32,
    /// 已推进的累计时钟，毫秒。
    pub clock_ms: u64,
}

/// 按时段轮转吸收多种材料并压成致密核的压缩机。
#[derive(Clone, Debug)]
pub struct Compressor {
    materials: Vec<Material>,
    s: CompressorSaved,
}

impl Compressor {
    /// 按给定材料表顺序创建压缩机。
    pub fn new(materials: Vec<Material>) -> Self {
        let n = materials.len();
        Self {
            materials,
            s: CompressorSaved {
                progress: vec![0; n],
                ..Default::default()
            },
        }
    }

    /// 第 `index` 种材料当前的已吸收份数。
    pub fn progress(&self, index: usize) -> u64 {
        self.s.progress[index]
    }

    /// 当前累计时钟，毫秒。
    pub fn clock_ms(&self) -> u64 {
        self.s.clock_ms
    }

    /// 推进 `dt_ms` 毫秒。每个满 10 毫秒的时段末，`take(i)` 被依次调用，返回真表示材料
    /// `i` 此刻有 1 份可吸收并已由调用方扣除；第一个返回真的材料被吸收，轮转位置移到它后面。
    pub fn advance(&mut self, dt_ms: u64, mut take: impl FnMut(usize) -> bool) -> Vec<CoreMade> {
        let mut made = Vec::new();
        let n = self.materials.len();
        let mut left = dt_ms;
        while left > 0 {
            let need = (SLOT_MS - self.s.slot_ms) as u64;
            if left < need {
                self.s.slot_ms += left as u32;
                self.s.clock_ms += left;
                break;
            }
            left -= need;
            self.s.clock_ms += need;
            self.s.slot_ms = 0;
            for off in 0..n {
                let i = (self.s.cursor + off) % n;
                if take(i) {
                    self.s.cursor = (i + 1) % n;
                    self.s.progress[i] += 1;
                    if self.s.progress[i] >= self.materials[i].target {
                        self.s.progress[i] -= self.materials[i].target;
                        made.push(CoreMade {
                            material: self.materials[i].key,
                            at_ms: self.s.clock_ms,
                        });
                    }
                    break;
                }
            }
        }
        made
    }

    /// 导出可存档状态。
    pub fn save(&self) -> CompressorSaved {
        self.s.clone()
    }

    /// 读档。材料数不符时拒绝。
    pub fn load(&mut self, s: CompressorSaved) -> bool {
        if s.progress.len() != self.materials.len() {
            return false;
        }
        self.s = s;
        true
    }
}

/// 订单缺什么，直接显示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// 缺这些材料族的致密核，各缺 1 颗。
    Families(Vec<u16>),
}

/// 致密核图鉴：每族已获得的致密核数。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Atlas {
    cores: BTreeMap<u16, u64>,
    families: Vec<u16>,
}

impl Atlas {
    /// 以给定材料族编号列表建立空图鉴。
    pub fn new(families: Vec<u16>) -> Self {
        Self {
            cores: BTreeMap::new(),
            families,
        }
    }

    /// 为指定材料族记入一颗致密核。
    pub fn add(&mut self, family: u16) {
        *self.cores.entry(family).or_default() += 1;
    }

    /// 返回指定材料族已获得的致密核数。
    pub fn count(&self, family: u16) -> u64 {
        self.cores.get(&family).copied().unwrap_or(0)
    }

    /// 指定材料族是否已点亮（至少 1 颗）。
    pub fn lit(&self, family: u16) -> bool {
        self.count(family) > 0
    }

    /// 原初合金要求每族至少 1 颗致密核。
    pub fn alloy_check(&self) -> Result<(), Missing> {
        let miss: Vec<u16> = self
            .families
            .iter()
            .copied()
            .filter(|&f| !self.lit(f))
            .collect();
        if miss.is_empty() {
            Ok(())
        } else {
            Err(Missing::Families(miss))
        }
    }
}

/// 微粒收集器阵列：并行等于收集单元数，断电时进度暂停并保留。
#[derive(Clone, Debug, Default)]
pub struct Collector {
    /// 并行收集单元数。
    pub units: u32,
    /// 已累计的“单元·毫秒”，满 [`PARTICLE_MS`] 产出 1 份。
    progress: u64,
}

impl Collector {
    /// 按指定收集单元数创建收集器。
    pub fn new(units: u32) -> Self {
        Self { units, progress: 0 }
    }

    /// 返回当前份已累计的单元·毫秒进度。
    pub fn progress_ms(&self) -> u64 {
        self.progress
    }

    /// 推进 `dt_ms` 毫秒，返回产出的份数。每多一个单元，进度快一倍速。
    pub fn advance(&mut self, dt_ms: u64, powered: bool) -> u64 {
        if !powered {
            return 0;
        }
        self.progress += dt_ms * self.units as u64;
        let n = self.progress / PARTICLE_MS;
        self.progress %= PARTICLE_MS;
        n
    }

    /// 导出已累计的单元·毫秒进度。
    pub fn save(&self) -> u64 {
        self.progress
    }

    /// 读回已累计的单元·毫秒进度。
    pub fn load(&mut self, progress: u64) {
        self.progress = progress;
    }
}

/// 解析批次的星痕副产物。连续解析相邻升序样本多得一枚，重复同级只给基础份额。
pub fn star_marks(previous: u8, current: u8) -> u64 {
    if !(1..=7).contains(&current) {
        return 0;
    }
    1 + u64::from(previous > 0 && current == previous.saturating_add(1))
}
