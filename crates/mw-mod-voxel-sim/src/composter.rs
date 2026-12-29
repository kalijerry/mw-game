//! 堆肥桶（`base:composter`）纯底座状态与模拟信号规则。
//!
//! 填充层数为 `0..=7`（0 为空，7 为已填满待成熟），成熟后为 `8`（[`COMPOSTER_READY`]），
//! 右键即可取出 `bone_meal` 并归零。[`ComposterMap::signal`] 向信号电路比较器提供 `0..=8` 读数。

use crate::cells::Pos;
use crate::random_tick::{mix64, pos_hash};
use mw_runtime::{Reader, Writer};
use std::collections::BTreeMap;

/// 堆肥桶方块名。
pub const COMPOSTER_BLOCK: &str = "base:composter";
/// 堆肥桶填满层数（达到后经成熟步变为 [`COMPOSTER_READY`]）。
pub const COMPOSTER_FULL: u8 = 7;
/// 堆肥桶就绪层数（可产出 `bone_meal`，同时也是最大模拟信号等级）。
pub const COMPOSTER_READY: u8 = 8;
/// 堆肥桶状态段的可选标记字节（与流体、树叶、随机刻标记互不冲突）。
pub(crate) const COMPOSTER_TAG: u8 = 0xFB;

/// 往堆肥桶投入有机物的结算结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompostOutcome {
    /// 物品不可堆肥，或桶已满/已就绪无法继续投入。
    Rejected,
    /// 投入被消耗但本次概率未触发加层。
    NoChange,
    /// 投入成功，当前层数升至 `1..=6`。
    Filled(u8),
    /// 投入成功，达到满层（`7`），等待成熟产出骨粉。
    Full,
}

/// 堆肥物品的填层概率（千分比），不可堆肥返回 `None`。
pub fn compost_chance_permille(item_key: &str) -> Option<u16> {
    let key = item_key.strip_prefix("base:").unwrap_or(item_key);
    if matches!(
        key,
        "bread" | "trunk_fungus_large" | "produce_wheat" | "melon" | "pumpkin"
    ) {
        return Some(850);
    }
    if matches!(
        key,
        "produce_carrot"
            | "produce_potato"
            | "produce_beet"
            | "produce_melon"
            | "produce_pumpkin"
            | "glow_mushroom"
            | "shroom_brown"
            | "shroom_red"
            | "shroom_pale"
    ) {
        return Some(650);
    }
    if matches!(
        key,
        "produce_cane"
            | "produce_bamboo"
            | "cactus"
            | "glow_berry"
            | "leaf_vine"
            | "moss_block"
            | "cave_moss"
            | "trunk_fungus"
            | "fern"
            | "reed"
            | "cattail"
            | "grass_tuft"
            | "tall_grass"
    ) || key.starts_with("flower_")
        || key.starts_with("bloom_")
    {
        return Some(500);
    }
    if key.starts_with("seed_")
        || key.starts_with("sapling_")
        || key.starts_with("leaves")
        || matches!(key, "kelp" | "flora_kelp" | "fiber" | "berry")
    {
        return Some(300);
    }
    None
}

/// 所有非空堆肥桶的状态表（按 64 位坐标升序存储，空桶不占条目）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ComposterMap {
    levels: BTreeMap<Pos, u8>,
}

impl ComposterMap {
    /// 是否没有任何非空堆肥桶记录。
    pub fn is_empty(&self) -> bool {
        self.levels.is_empty()
    }

    /// 读取指定坐标的堆肥桶层数（`0..=8`，未记录返回 `0`）。
    pub fn level(&self, pos: Pos) -> u8 {
        self.levels.get(&pos).copied().unwrap_or(0)
    }

    /// 读取指定坐标堆肥桶向比较器提供的模拟信号强度（`0..=8`）。
    pub fn signal(&self, pos: Pos) -> u8 {
        self.level(pos).min(COMPOSTER_READY)
    }

    /// 直接设置堆肥桶层数（`0` 删除记录，超出 [`COMPOSTER_READY`] 夹紧）。
    pub fn set_level(&mut self, pos: Pos, level: u8) {
        let clamped = level.min(COMPOSTER_READY);
        if clamped == 0 {
            self.levels.remove(&pos);
        } else {
            self.levels.insert(pos, clamped);
        }
    }

    /// 清除指定坐标的堆肥桶记录（方块被拆或替换时调用）。
    pub fn remove(&mut self, pos: Pos) {
        self.levels.remove(&pos);
    }

    /// 向堆肥桶投入一件物品；空桶（第 0 层）首次投入必进第 1 层，之后按确定性概率升层。
    pub fn add_item(&mut self, pos: Pos, item_key: &str, seed: u64, salt: u64) -> CompostOutcome {
        let Some(chance) = compost_chance_permille(item_key) else {
            return CompostOutcome::Rejected;
        };
        let cur = self.level(pos);
        if cur >= COMPOSTER_FULL {
            return CompostOutcome::Rejected;
        }
        let roll = mix64(pos_hash(pos) ^ seed ^ mix64(salt.wrapping_add(u64::from(cur)))) % 1000;
        let rises = cur == 0 || roll < u64::from(chance);
        if !rises {
            return CompostOutcome::NoChange;
        }
        let next = cur + 1;
        self.levels.insert(pos, next);
        if next >= COMPOSTER_FULL {
            CompostOutcome::Full
        } else {
            CompostOutcome::Filled(next)
        }
    }

    /// 将所有已达满层（`7`）且位于 `active_chunks`（为 `None` 时全部）的堆肥桶转为就绪（`8`）。
    /// 返回本次成熟的桶数量。
    pub fn settle_full(
        &mut self,
        active_chunks: Option<&std::collections::BTreeSet<Pos>>,
    ) -> usize {
        let mut settled = 0usize;
        for (&pos, level) in &mut self.levels {
            if *level != COMPOSTER_FULL {
                continue;
            }
            let chunk = pos.map(|v| v.div_euclid(mw_world::coord(mw_world::CHUNK_SIZE)));
            if active_chunks.is_some_and(|set| !set.contains(&chunk)) {
                continue;
            }
            *level = COMPOSTER_READY;
            settled += 1;
        }
        settled
    }

    /// 从已就绪（`8`）的堆肥桶取出骨粉并重置为 `0`；未就绪返回 `false`。
    pub fn harvest(&mut self, pos: Pos) -> bool {
        if self.level(pos) != COMPOSTER_READY {
            return false;
        }
        self.levels.remove(&pos);
        true
    }

    /// 编码可选段（空表不写）。
    pub(crate) fn encode(&self, w: &mut Writer) {
        if self.levels.is_empty() {
            return;
        }
        w.u8(COMPOSTER_TAG).u32(self.levels.len() as u32);
        for (&pos, &level) in &self.levels {
            w.coords(pos).u8(level);
        }
    }

    /// 解码可选段，`tag` 已读取。
    pub(crate) fn decode_section(&mut self, r: &mut Reader) -> Result<(), String> {
        let n = r.u32()?;
        let mut prev: Option<Pos> = None;
        for _ in 0..n {
            let pos = r.coords()?;
            if prev.is_some_and(|q| q >= pos) {
                return Err("堆肥桶坐标未严格升序".into());
            }
            prev = Some(pos);
            let level = r.u8()?;
            if level == 0 || level > COMPOSTER_READY {
                return Err("堆肥桶层数超出有效范围".into());
            }
            self.levels.insert(pos, level);
        }
        Ok(())
    }
}
