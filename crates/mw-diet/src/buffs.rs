//! 营养均衡、饮食多样性记录及属性增益合成规则。

use crate::{pacing::decay, Category, NUTRIENT_CATS};
use std::collections::{BTreeSet, VecDeque};

/// 营养均衡状态：依次记录谷物、果蔬、肉蛋、奶四类营养值与衰减累积时间。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Nutrients {
    /// 四类营养值（`0..=100`），顺序与 [`NUTRIENT_CATS`] 一致。
    pub vals: [u8; 4],
    pub(crate) acc_ms: u32,
}
impl Nutrients {
    /// 新建四类营养值均为 0 的状态。
    pub fn new() -> Self {
        Self::default()
    }
    /// 按有效饱足值均分增加命中营养类别的数值（每点贡献 `10 / 命中类别数`，封顶 100）。
    pub fn eat(&mut self, effective_satiety: u32, cats: &[Category]) {
        let seen = NUTRIENT_CATS.map(|c| cats.contains(&c));
        let n = seen.iter().filter(|&&v| v).count() as u64;
        if n == 0 {
            return;
        }
        let gain = u64::from(effective_satiety) * 10 / n;
        for (v, yes) in self.vals.iter_mut().zip(seen) {
            if yes {
                *v = (u64::from(*v) + gain).min(100) as u8;
            }
        }
    }
    /// 按游戏时间衰减营养值：每 `120_000` 毫秒每类减 1，最低为 0。
    pub fn tick(&mut self, dt_ms: u64) {
        let n = decay(&mut self.acc_ms, dt_ms, 120000);
        self.vals = self.vals.map(|v| v.saturating_sub(n));
    }
    /// 返回达到 50 以上的营养增益标识；四类全部达标时附加均衡增益标识。
    pub fn active(&self) -> Vec<&'static str> {
        let ids = [
            "base:buff_nutrient_grain",
            "base:buff_nutrient_produce",
            "base:buff_nutrient_meat",
            "base:buff_nutrient_dairy",
        ];
        let mut out: Vec<_> = self
            .vals
            .into_iter()
            .zip(ids)
            .filter_map(|(n, id)| (n >= 50).then_some(id))
            .collect();
        if out.len() == 4 {
            out.push("base:buff_nutrient_balanced");
        }
        out
    }
}
/// 饮食多样性记录，保留最近 12 次进食的菜肴键。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variety(pub(crate) VecDeque<String>);
impl Variety {
    /// 追加一次进食的菜肴键；已有 12 条时移除最早一条。
    pub fn eat(&mut self, dish_key: &str) {
        if self.0.len() == 12 {
            self.0.pop_front();
        }
        self.0.push_back(dish_key.into());
    }
    /// 最近记录中不同菜肴键的数量。
    pub fn distinct(&self) -> u32 {
        self.0.iter().collect::<BTreeSet<_>>().len() as u32
    }
    /// 按不同菜肴数返回多样性档位：`0..=3` 为 0，`4..=6` 为 1，`7..=9` 为 2，其余为 3。
    pub fn tier(&self) -> u8 {
        match self.distinct() {
            0..=3 => 0,
            4..=6 => 1,
            7..=9 => 2,
            _ => 3,
        }
    }
    /// 预览再吃一次指定菜肴后的 `(不同菜肴数, 档位)`，不修改当前状态。
    pub fn preview(&self, dish_key: &str) -> (u32, u8) {
        let mut copy = self.clone();
        copy.eat(dish_key);
        (copy.distinct(), copy.tier())
    }
}

/// 饮食或药剂带来的属性增益（整数百分比）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buffs {
    /// 移动速度加成百分比。
    pub move_speed: i32,
    /// 自然回复加快百分比。
    pub regen: i32,
    /// 近战伤害加成百分比。
    pub melee: i32,
    /// 坠落伤害变化百分比（负数为减免）。
    pub fall_damage: i32,
    /// 制作速度加成百分比。
    pub craft: i32,
    /// 挖掘速度加成百分比。
    pub mine: i32,
}
/// 饮食增益子规则开关。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DietRules {
    /// 是否启用营养均衡增益。
    pub nutrients: bool,
    /// 是否启用饮食多样性增益。
    pub variety: bool,
}

/// 按当前营养值计算增益：各类达到 50 分别给予对应加成，全达标时额外制作 +5。
pub fn nutrient_buffs(n: &Nutrients) -> Buffs {
    let [grain, produce, meat, dairy] = n.vals.map(|v| v >= 50);
    Buffs {
        move_speed: i32::from(grain) * 5,
        regen: i32::from(produce) * 10,
        melee: i32::from(meat) * 10,
        fall_damage: i32::from(dairy) * -20,
        craft: i32::from(grain && produce && meat && dairy) * 5,
        mine: 0,
    }
}
/// 按多样性档位计算增益：0 档无增益，1 档回复 +10，2 档回复 +10 且制作/挖掘 +5，3 档及以上回复 +20 且制作/挖掘 +10。
pub fn variety_buffs(tier: u8) -> Buffs {
    let (regen, bonus) = match tier {
        0 => (0, 0),
        1 => (10, 0),
        2 => (10, 5),
        _ => (20, 10),
    };
    Buffs {
        regen,
        craft: bonus,
        mine: bonus,
        ..Buffs::default()
    }
}
impl Buffs {
    /// 移动速度倍率。
    pub fn speed_factor(self) -> f32 {
        (100 + self.move_speed).max(0) as f32 / 100.0
    }
    /// 挖掘速度倍率。
    pub fn mine_factor(self) -> f32 {
        (100 + self.mine).max(1) as f32 / 100.0
    }
    /// 近战伤害加成百分比。
    pub fn melee_percent(self) -> u32 {
        self.melee.max(0) as u32
    }
    /// 自然回复加快百分比。
    pub fn regen_percent(self) -> u32 {
        self.regen.max(0) as u32
    }
    /// 减免后的坠落伤害（向下取整）。
    pub fn fall_after(self, damage: u32) -> u32 {
        let keep = (100 + self.fall_damage).clamp(0, 100) as u64;
        (u64::from(damage) * keep / 100) as u32
    }
    /// 叠加两组增益：`regen` 封顶 30，`craft` 与 `mine` 封顶 15，其余字段饱和相加。
    pub fn merged(self, b: Self) -> Self {
        Self {
            move_speed: self.move_speed.saturating_add(b.move_speed),
            regen: self.regen.saturating_add(b.regen).min(30),
            melee: self.melee.saturating_add(b.melee),
            fall_damage: self.fall_damage.saturating_add(b.fall_damage),
            craft: self.craft.saturating_add(b.craft).min(15),
            mine: self.mine.saturating_add(b.mine).min(15),
        }
    }
}
/// 按规则开关合并营养均衡与饮食多样性增益。
pub fn combine(rules: &DietRules, n: &Nutrients, v: &Variety) -> Buffs {
    let a = if rules.nutrients {
        nutrient_buffs(n)
    } else {
        Buffs::default()
    };
    let b = if rules.variety {
        variety_buffs(v.tier())
    } else {
        Buffs::default()
    };
    a.merged(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_bread_already_shows_up() {
        let mut n = Nutrients::new();
        n.eat(5, &[Category::Grain]);
        let b = nutrient_buffs(&n);
        assert_eq!(b.speed_factor(), 1.05);
        assert_eq!(b.melee_percent(), 0);
    }

    #[test]
    fn fall_and_mining_factors() {
        let b = Buffs {
            fall_damage: -20,
            mine: 10,
            ..Buffs::default()
        };
        assert_eq!(b.fall_after(10), 8);
        assert_eq!(b.fall_after(1), 0);
        assert_eq!(b.mine_factor(), 1.1);
        assert_eq!(Buffs::default().fall_after(7), 7);
    }
}
