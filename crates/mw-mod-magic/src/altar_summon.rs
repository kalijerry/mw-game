//! 召材：在刻线环上嵌一块同径阵石，供奉台隔心相对。下一次完整读环才结算。

use crate::{AltarView, RiteAltar};
use mw_rites::magic_ritual_circles_1::CIRCLES;
use mw_rites::magic_ritual_circles_2::CIRCLE_MARK;
use mw_runtime::sites::Site;

const STAND: &str = "base:ritual_offering_stand";
const HERB: &str = "base:herb_bundle";
const PRESS: u8 = 4;
const VENT: u8 = 8;
const LAMP: u8 = 16;
const PRODUCTS: [&str; 3] = ["stable_core", "stabilizer_brick", "ritual_trigger"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Summon {
    layout: [u8; 3],
    missing: [u8; 3],
    pending: u8,
    product: u8,
    count: u8,
    interrupted: bool,
}

impl Summon {
    pub fn bytes(self) -> [u8; 10] {
        let [a, b, c] = self.layout;
        [
            a,
            b,
            c,
            self.pending,
            self.product,
            self.count,
            u8::from(self.interrupted),
            self.missing[0],
            self.missing[1],
            self.missing[2],
        ]
    }

    pub fn read(b: &[u8]) -> Result<Self, String> {
        if b[..3].iter().any(|&v| v > 31 || v & 3 == 3)
            || b[3] > 3
            || b[4] > 2
            || b[5] > 6
            || b[6] > 1
            || (b[3] != 0 && (b[5] != 0 || b[usize::from(b[3] - 1)] & 3 == 0))
        {
            return Err("召材记录无效".into());
        }
        Ok(Self {
            layout: [b[0], b[1], b[2]],
            missing: [b[7], b[8], b[9]],
            pending: b[3],
            product: b[4],
            count: b[5],
            interrupted: b[6] != 0,
        })
    }

    pub fn stock(self) -> Vec<(String, u64)> {
        if self.count == 0 {
            return vec![];
        }
        vec![(
            PRODUCTS[usize::from(self.product)].into(),
            self.count.into(),
        )]
    }

    pub fn unload(&mut self, item: &str, n: u8) -> Result<Vec<u8>, String> {
        if item != PRODUCTS[usize::from(self.product)] || n == 0 || n > self.count {
            return Err("召材产物不足".into());
        }
        self.count -= n;
        Ok(vec![])
    }

    pub fn scan(&mut self, i: usize, names: &[String]) -> bool {
        let mut stones = 0;
        let mut stands = 0;
        let mut flags = 0;
        let mut balanced = true;
        let mut gaps = 0;
        for (name, opposite) in names.iter().zip(names.iter().rev()) {
            match name.as_str() {
                CIRCLE_MARK => (),
                STAND => {
                    stands += 1;
                    balanced &= opposite == STAND;
                }
                "base:stability_press" => flags |= PRESS,
                "base:free_essence_vent" => flags |= VENT,
                "base:instability_indicator" => flags |= LAMP,
                key if key == CIRCLES[i].0 => stones += 1,
                _ => gaps += 1,
            }
        }
        self.missing[i] = gaps;
        let valid = gaps == 0 && stones == 1 && stands <= 4;
        if valid && balanced {
            flags |= stands / 2;
        }
        let old = std::mem::replace(&mut self.layout[i], flags);
        if self.interrupted && self.count == 0 && flags & 3 != 0 && flags != old {
            self.interrupted = false;
        }
        if usize::from(self.pending) == i + 1 {
            self.pending = 0;
            self.interrupted = old != flags;
            if self.interrupted {
                // 储量与草药已经用掉；泄放口能保住引信。
                self.product = 2;
                self.count = u8::from(old & VENT != 0 && flags & VENT != 0);
            } else {
                self.product = u8::from(flags & PRESS != 0);
                self.count = CIRCLES[i].2 * (flags & 3);
            }
        }
        valid || names.iter().all(|n| n == CIRCLE_MARK)
    }
}

impl AltarView {
    /// 已安装规划杖时，依次报出三圈未铺设的格数。
    pub fn ring_gaps(&self) -> Option<String> {
        let [a, b, c] = self.summon.missing;
        self.offerings
            .contains_key("base:ritual_planner")
            .then(|| format!("{a} / {b} / {c}"))
    }

    fn selected(&self) -> Option<usize> {
        // 普通仪式仍取最大整圈，召材取最大的成对供奉环。
        self.summon.layout.iter().rposition(|flags| flags & 3 != 0)
    }

    /// 召材所用半径、草药束和储量，供投入引信前核对。
    pub fn summon_cost(&self) -> Option<String> {
        let (_, radius, tier) = CIRCLES[self.selected()?];
        Some(format!("{} / {} / {}", radius, tier, 500 * u32::from(tier)))
    }

    pub(crate) fn can_ignite(&self) -> bool {
        self.selected().is_some_and(|i| {
            let tier = u32::from(CIRCLES[i].2);
            self.summon.layout[i] & 3 != 0
                && self.summon.pending == 0
                && self.summon.count == 0
                && self.cur >= 500 * tier
                && self.offerings.get(HERB).copied().unwrap_or(0) >= tier
        })
    }

    /// 面板显示召材状态；装指示灯时同时显示稳定对数与产量。
    pub fn summon_status(&self) -> (&'static str, String) {
        let s = self.summon;
        if s.pending != 0 {
            return ("altar_running", String::new());
        }
        if s.interrupted {
            return ("altar_broken", s.count.to_string());
        }
        if s.count > 0 {
            return ("altar_output", s.count.to_string());
        }
        if let Some(i) = self
            .selected()
            .or_else(|| CIRCLES.iter().position(|c| c.1 == self.circle))
        {
            let flags = s.layout[i];
            if flags & LAMP != 0 {
                let pairs = flags & 3;
                return (
                    "altar_meter",
                    format!("{} / {}", pairs, pairs * CIRCLES[i].2),
                );
            }
        }
        (
            "altar_pairs",
            self.selected().map_or(0, |i| s.layout[i] & 3).to_string(),
        )
    }
}

impl RiteAltar {
    pub(crate) fn ignite(&mut self) -> Result<Vec<u8>, String> {
        let v = self.view();
        if !v.can_ignite() || !self.field.rings.is_empty() {
            return Err("请检查法阵、供奉台、储量和出货盘，等扫描完成".into());
        }
        let i = v.selected().ok_or("缺法阵")?;
        let tier = u32::from(CIRCLES[i].2);
        self.env.spend(500 * tier).map_err(|e| e.to_string())?;
        *self.offerings.entry(HERB.into()).or_default() -= tier;
        self.offerings.retain(|_, n| *n > 0);
        self.field.summon.pending = CIRCLES[i].2;
        self.field.summon.interrupted = false;
        Ok(vec![])
    }
}
