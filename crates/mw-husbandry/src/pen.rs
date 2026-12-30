//! 饲养栏、共用食槽与家畜繁殖产出的确定性规则。

use mw_genome::{Accum, Space};
use std::collections::BTreeMap;

/// 饲养栏内单个动物物种的定义。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnimalDef {
    /// 动物物种标识。
    pub id: String,
    /// 单次产出周期时长（毫秒）。
    pub cycle_ms: u64,
    /// 每周期消耗的饲料物品 ID。
    pub feed_item: String,
    /// 每周期消耗的饲料微份数。
    pub feed_micro: u32,
    /// 每周期产物列表 `(物品 ID, 千分件速率)`。
    pub products: Vec<(String, u32)>,
    /// 妊娠持续时长（毫秒）。
    pub gestation_ms: u64,
    /// 幼年成长至成年的时长（毫秒）。
    pub juvenile_ms: u64,
    /// 每淘汰一只成年个体产出的物品列表 `(物品 ID, 数量)`。
    pub cull: Vec<(String, u32)>,
}

/// 饲养栏共用食槽，按饲料物品 ID 记录当前剩余微份数。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Trough(pub BTreeMap<String, u32>);

/// 往饲养栏添加个体或发起繁殖失败的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PenErr {
    /// 饲养栏已达到地面格数决定的容量上限。
    Full,
    /// 对应物种不存在或当前没有空闲的成年配对。
    NoPair,
    /// 食槽饲料不足，记录缺口微份数。
    Feed {
        /// 缺少的饲料微份数。
        missing_micro: u32,
    },
}

/// 饲养栏推进期间产生的状态事件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PenEvent {
    /// 成年个体产出物品。
    Produced {
        /// 产出的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 产出物品 ID。
        item: String,
        /// 产出数量。
        n: u32,
    },
    /// 成年个体因饲料或输出空间不足暂停。
    Paused {
        /// 暂停发生的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 物种在定义列表中的下标。
        species: u16,
        /// 暂停原因。
        why: PenStall,
    },
    /// 妊娠个体产下幼崽。
    Born {
        /// 出生时的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 物种在定义列表中的下标。
        species: u16,
    },
    /// 幼年个体成长为成年个体。
    Matured {
        /// 成年时的游戏时间戳（毫秒）。
        at_ms: u64,
        /// 物种在定义列表中的下标。
        species: u16,
    },
}

/// 饲养栏内个体暂停生产的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PenStall {
    /// 食槽中对应饲料不足。
    Feed {
        /// 缺少的饲料微份数。
        missing_micro: u32,
    },
    /// 输出空间不足，记录 `(物品 ID, 缺口数量)`。
    Space(Vec<(String, u32)>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    Pregnant,
    Young,
    Ready,
    Running,
    Paused,
    Idle,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Resident {
    pub species: u16,
    pub phase: Phase,
    pub due: u64,
    pub accs: BTreeMap<String, Accum>,
}

mod resident;

/// Stable vector order is also the tie-breaker over a shared trough.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pen {
    pub(crate) cells: u32,
    pub(crate) animals: Vec<Resident>,
}

impl Pen {
    /// 按地面格数创建空饲养栏（每 4 格容纳 1 只个体）。
    pub fn new(cells: u32) -> Self {
        Self {
            cells,
            animals: Vec::new(),
        }
    }
    /// 调整饲养栏地面格数，不低于当前个体占用所需格数。
    pub fn resize(&mut self, cells: u32) {
        self.cells = cells.max(self.occupied() * 4);
    }
    /// 返回当前地面格数对应的个体容量上限。
    pub fn capacity(&self) -> u32 {
        self.cells / 4
    }
    /// 返回当前栏内个体总数（含妊娠与幼年个体）。
    pub fn occupied(&self) -> u32 {
        self.animals.len() as u32
    }
    /// 栏内居民使用的最大物种下标，空栏为 `None`，用于核对存档物种表。
    pub fn max_species(&self) -> Option<u16> {
        self.animals.iter().map(|a| a.species).max()
    }
    /// 返回指定物种当前的成年个体数。
    pub fn adults(&self, species: u16) -> u32 {
        self.animals
            .iter()
            .filter(|a| a.species == species && a.adult())
            .count() as u32
    }
    fn add(&mut self, species: u16, due: u64, phase: Phase) {
        self.animals.push(Resident {
            species,
            due,
            phase,
            accs: BTreeMap::new(),
        });
    }
    /// 放入一只指定物种的成年个体，栏满时返回 [`PenErr::Full`]。
    pub fn add_adult(&mut self, species: u16, now_ms: u64) -> Result<(), PenErr> {
        if self.occupied() >= self.capacity() {
            return Err(PenErr::Full);
        }
        self.add(species, now_ms, Phase::Ready);
        Ok(())
    }
    /// 若容量充足、存在空闲成年配对且食槽饲料足够两份，扣除饲料并新增妊娠个体。
    pub fn start_breeding(
        &mut self,
        species: u16,
        now_ms: u64,
        defs: &[AnimalDef],
        t: &mut Trough,
    ) -> Result<(), PenErr> {
        if self.occupied() >= self.capacity() {
            return Err(PenErr::Full);
        }
        let pairs = self
            .animals
            .iter()
            .filter(|a| a.species == species && a.phase == Phase::Pregnant)
            .count() as u32;
        if self.adults(species) / 2 <= pairs {
            return Err(PenErr::NoPair);
        }
        let d = defs.get(species as usize).ok_or(PenErr::NoPair)?;
        let have = t.0.get(&d.feed_item).copied().unwrap_or(0);
        let needed = u64::from(d.feed_micro) * 2;
        if u64::from(have) < needed {
            return Err(PenErr::Feed {
                missing_micro: (needed - u64::from(have)).min(u64::from(u32::MAX)) as u32,
            });
        }
        *t.0.entry(d.feed_item.clone()).or_default() -= needed as u32;
        self.add(
            species,
            now_ms.saturating_add(d.gestation_ms),
            Phase::Pregnant,
        );
        Ok(())
    }

    /// 将栏内个体推进到 `now_ms`，按 `cycle_percent` 缩放产出周期并返回全部事件。
    pub fn advance_to(
        &mut self,
        now_ms: u64,
        defs: &[AnimalDef],
        t: &mut Trough,
        cycle_percent: u32,
        out: &dyn Space,
    ) -> Vec<PenEvent> {
        let mut events = Vec::new();
        let mut retry = vec![true; self.animals.len()];
        loop {
            let next = self
                .animals
                .iter()
                .enumerate()
                .filter_map(|(i, a)| {
                    if a.phase == Phase::Idle || a.due > now_ms || !retry[i] {
                        return None;
                    }
                    Some((
                        if a.phase == Phase::Paused {
                            now_ms
                        } else {
                            a.due
                        },
                        i,
                    ))
                })
                .min();
            let Some((at, i)) = next else { break };
            let a = &mut self.animals[i];
            let Some(d) = defs.get(a.species as usize) else {
                retry[i] = false;
                continue;
            };
            a.step(at, d, t, cycle_percent, out, &mut events);
            retry[i] = a.phase != Phase::Paused;
        }
        events
    }

    /// 若该物种定义了淘汰产物，将成年个体裁减至最多 `keep` 只并返回产物清单。
    pub fn cull_to(&mut self, species: u16, keep: u32, defs: &[AnimalDef]) -> Vec<(String, u32)> {
        let Some(d) = defs.get(species as usize) else {
            return vec![];
        };
        let total = self.adults(species).saturating_sub(keep);
        if d.cull.is_empty() || total == 0 {
            return vec![];
        }
        let mut remaining = total;
        self.animals.retain(|a| {
            if remaining != 0 && a.species == species && a.adult() {
                remaining -= 1;
                false
            } else {
                true
            }
        });
        d.cull
            .iter()
            .map(|(name, n)| (name.clone(), n.saturating_mul(total)))
            .collect()
    }
}
