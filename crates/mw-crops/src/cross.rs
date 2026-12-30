//! 露天作物相邻杂交判定规则。
//!
//! 根据周围成熟亲本数量计算杂交概率，并使用确定性随机数源选择亲本、
//! 判定突变表命中并继承数值性状。

use crate::{inherit_traits, CropTable, Traits};
use mw_genome::{mutate_rows, purpose, Roller, SiteView};

/// 参与杂交判定的成熟邻株快照。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mature {
    /// 用于稳定排序与去重的位置编号。
    pub pos_id: u32,
    /// 作物在 [`CropTable`] 中的编号。
    pub crop: u16,
    /// 该邻株携带的数值性状。
    pub traits: Traits,
}

/// 杂交或取种得到的子代结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Offspring {
    /// 子代作物在 [`CropTable`] 中的编号。
    pub crop: u16,
    /// 子代继承得到的数值性状。
    pub traits: Traits,
}

/// 按成熟邻株数返回基础杂交概率（万分比）：不足 2 株为 0，2/3/4+ 株分别为 1000/1500/2000。
pub fn cross_chance(mature_neighbors: usize) -> u16 {
    match mature_neighbors {
        0 | 1 => 0,
        2 => 1000,
        3 => 1500,
        _ => 2000,
    }
}

// Keep row ordinals stable and separate from the crop choice and trait rolls.
struct Rows<'a>(&'a mut dyn Roller);
impl Roller for Rows<'_> {
    fn next(&mut self, p: u32) -> u16 {
        self.0.next(purpose::CROPS | 0x10000 | (p & 0xffff))
    }
}

/// 基于去重排序后的成熟邻株列表尝试一次确定性杂交，未触发时返回 `None`。
pub fn try_cross(
    t: &CropTable,
    nb: &[Mature],
    site: &dyn SiteView,
    r: &mut dyn Roller,
) -> Option<Offspring> {
    let mut parents = nb.to_vec();
    parents.sort_by_key(|x| x.pos_id);
    parents.dedup_by_key(|x| x.pos_id);
    let n = parents.len();
    if n < 2 || r.next(purpose::CROPS | 1) >= cross_chance(n) {
        return None;
    }
    let i = usize::from(r.next(purpose::CROPS | 2)) % n;
    let j = usize::from(r.next(purpose::CROPS | 3)) % (n - 1);
    let (a, b) = (parents[i], parents[j + usize::from(j >= i)]);
    let hit = mutate_rows(&t.mutations, (a.crop, b.crop), site, &mut Rows(r)).hit;
    let crop = match hit {
        Some(row) => t.mutations.rules[row].result,
        None if r.next(purpose::CROPS | 4) < 5000 => a.crop,
        None => b.crop,
    };
    Some(Offspring {
        crop,
        traits: inherit_traits(a.traits, b.traits, r),
    })
}
