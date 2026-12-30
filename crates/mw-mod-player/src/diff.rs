//! 差量与玩家状态之间的叠加和比对。

use crate::rec::{from_rec, to_rec};
use crate::stage::{PlayerStage, PlayerWrite};
use crate::PlayerCore;
use mw_items::{Inventory, ItemRegistry, PlayerInv};

/// 区域数：0 主背包（含快捷栏）、1 升级槽、2 背部槽、3 收纳包、4 副手、5 合成格、6 饰品槽、7 护甲槽、8 绑定储物箱。
pub(crate) const AREAS: u8 = 9;

fn area(p: &PlayerInv, a: u8) -> &Inventory {
    match a {
        0 => &p.inv,
        1 => &p.upgrades,
        2 => &p.back,
        3 => &p.pack,
        4 => &p.off,
        5 => &p.grid,
        6 => &p.trinkets,
        7 => &p.armor,
        _ => &p.bound,
    }
}

pub(crate) fn area_mut(p: &mut PlayerInv, a: u8) -> &mut Inventory {
    match a {
        0 => &mut p.inv,
        1 => &mut p.upgrades,
        2 => &mut p.back,
        3 => &mut p.pack,
        4 => &mut p.off,
        5 => &mut p.grid,
        6 => &mut p.trinkets,
        7 => &mut p.armor,
        _ => &mut p.bound,
    }
}

/// 把写入集合叠加到玩家状态上。越界格与无法还原的记录被跳过。
pub(crate) fn overlay(reg: &ItemRegistry, core: &mut PlayerCore, w: &PlayerWrite) {
    if let Some(m) = w.mode {
        core.mode = m;
    }
    if let Some(p) = w.pose {
        core.pose = p;
    }
    if let Some(rp) = w.respawn {
        core.respawn = rp;
    }
    if let Some(prog) = w.progress {
        core.progress = prog;
    }
    // 升级槽与背部槽先落，格数跟上之后再写主背包与收纳包。
    for part in [true, false] {
        for (&(a, i), rec) in &w.slots {
            if (a == 1 || a == 2) != part {
                continue;
            }
            let inv = area_mut(&mut core.inv, a);
            let i = usize::from(i);
            if i >= inv.len() {
                continue;
            }
            match rec {
                None => inv.set(i, None),
                Some(r) => {
                    if let Some(s) = from_rec(reg, r) {
                        inv.set(i, Some(s));
                    }
                }
            }
        }
        if part && w.slots.keys().any(|&(a, _)| a == 1 || a == 2) {
            core.inv.fit(reg);
        }
    }
    if let Some(s) = w.selected {
        core.inv.select(usize::from(s));
    }
    if let Some(list) = &w.locked {
        let len = core.inv.inv.len();
        core.inv.locked = list
            .iter()
            .map(|&i| usize::from(i))
            .filter(|&i| i < len)
            .collect();
    }
    if let Some(rec) = &w.cursor {
        core.inv.cursor.0 = rec.as_ref().and_then(|r| from_rec(reg, r));
    }
}

impl PlayerStage {
    /// 取玩家的写入集合叠加后的状态副本。
    pub(crate) fn overlaid(
        &self,
        reg: &ItemRegistry,
        base: &PlayerCore,
        player: u64,
    ) -> PlayerCore {
        let mut core = base.clone();
        if let Some(w) = self.players.get(&player) {
            overlay(reg, &mut core, w);
        }
        core
    }

    /// 把 `before` 到 `after` 的所有差异写成绝对值，覆盖此前对同一项的写入。
    pub(crate) fn record(
        &mut self,
        reg: &ItemRegistry,
        player: u64,
        before: &PlayerCore,
        after: &PlayerCore,
    ) {
        if before == after {
            return;
        }
        let w = self.players.entry(player).or_default();
        if before.mode != after.mode {
            w.mode = Some(after.mode);
        }
        if before.pose != after.pose {
            w.pose = Some(after.pose);
        }
        if before.respawn != after.respawn {
            w.respawn = Some(after.respawn);
        }
        if before.progress != after.progress {
            w.progress = Some(after.progress);
        }
        let (b, a) = (&before.inv, &after.inv);
        for ar in 0..AREAS {
            let (bi, ai) = (area(b, ar), area(a, ar));
            for i in 0..ai.len() {
                if bi.get(i) != ai.get(i) {
                    w.slots
                        .insert((ar, i as u16), ai.get(i).map(|s| to_rec(reg, s)));
                }
            }
        }
        if b.selected != a.selected {
            w.selected = Some(a.selected as u8);
        }
        if b.locked != a.locked {
            let mut list: Vec<u16> = a
                .locked
                .iter()
                .filter_map(|&i| u16::try_from(i).ok())
                .collect();
            list.sort_unstable();
            list.dedup();
            w.locked = Some(list);
        }
        if b.cursor != a.cursor {
            w.cursor = Some(a.cursor.0.map(|s| to_rec(reg, s)));
        }
        if w.is_empty() {
            self.players.remove(&player);
        }
    }
}
