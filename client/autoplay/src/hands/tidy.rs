//! 从 `hands` 拆出：`tidy`、`cheapest`、`armed` 等。

use super::*;

/// 背包操作。
pub fn inv(kind: u8, slot: usize, slot2: u16, button: u8) -> Action {
    Action::Inv(InvOp {
        kind,
        slot: slot as u16,
        slot2,
        button,
    })
}

impl Bot {
    /// 背包快满时丢掉多余的土石。留一组垫脚用。
    pub fn tidy(&mut self) -> Result<(), Stuck> {
        const JUNK: [&str; 12] = [
            "dirt",
            "gravel",
            "cobble",
            "grass",
            "sand",
            "leaves",
            "limestone",
            "sandstone",
            "deep_stone",
            "red_sand",
            "clay",
            "stone",
        ];
        let free = self.inv.inv.slots().iter().filter(|s| s.is_none()).count();
        if free > 4 {
            return Ok(());
        }
        for key in JUNK {
            for _ in 0..4 {
                let many = self.free(key) > 96
                    || (key != "cobble" && self.free(key) > 0 && !self.kept.contains_key(key));
                if !many {
                    break;
                }
                let Some(slot) = self.slot_of(key) else { break };
                self.hold_slot(slot)?;
                let count = self.inv.held().map_or(0, |s| s.count);
                let aim = self.game.throw_aim();
                self.click(Action::Throw {
                    from: FROM_HELD,
                    count,
                    aim,
                })?;
            }
        }
        if self.room() < 6 && self.stow().is_ok() && self.room() > 6 {
            return Ok(());
        }
        // 土石丢完还是挤，箱子也用不上，就从最不值钱的一格丢起。
        // 丢在窄处会自己捡回来，所以只试几次，不硬等。
        for _ in 0..12 {
            if self.inv.inv.slots().iter().filter(|s| s.is_none()).count() >= 8 {
                break;
            }
            let Some(slot) = self.cheapest() else { break };
            self.hold_slot(slot)?;
            let count = self.inv.held().map_or(0, |s| s.count);
            let aim = self.game.throw_aim();
            self.diary.all.dropped += 1;
            self.click(Action::Throw {
                from: FROM_HELD,
                count,
                aim,
            })?;
        }
        if self.diary.loud {
            let all: Vec<_> = self
                .inv
                .inv
                .slots()
                .iter()
                .flatten()
                .map(|s| format!("{}×{}", self.items.get(s.item).key, s.count))
                .collect();
            eprintln!("    背包 {all:?} 留 {:?}", self.kept);
        }
        // 往丢的反方向走开几步，不然刚丢的又吸回来。
        let here = self.feet();
        let ahead = self
            .game
            .player()
            .look
            .direction()
            .with_y(0.0)
            .normalize_or(glam::Vec3::X);
        let side = move |p| (crate::path::mid(p) - here).dot(ahead);
        let away = move |_: &Bot, p| crate::path::mid(p).distance(here) > 4.5 && side(p) < 1.0;
        let _ = self.go(here - ahead * 5.0, &away);
        match self.empty_slot() {
            Some(_) => Ok(()),
            None => Err("背包全满，丢掉土石后仍没有空格".into()),
        }
    }

    /// 重新弄来最省事的一格：按来源表估的秒数乘件数。工具、床和留用的不算，没有来源的战利品算零。
    pub(super) fn cheapest(&self) -> Option<usize> {
        let worth = |i: usize| {
            let s = self.inv.inv.get(i)?;
            let def = self.items.get(s.item);
            let kept = self.kept.get(&def.key).is_some_and(|n| *n > 0);
            if def.tool.is_some() || def.key.ends_with("_sword") || def.key == "bed" || kept {
                return None;
            }
            let secs = self.book.cost(&def.key);
            Some((
                if secs.is_finite() {
                    secs * f64::from(s.count)
                } else {
                    0.0
                },
                i,
            ))
        };
        (0..self.inv.inv.slots().len())
            .filter_map(worth)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|w| w.1)
    }

    /// 有把像样的武器。
    pub fn armed(&self) -> bool {
        ["iron_sword", "wooden_sword"]
            .iter()
            .any(|k| self.have(k) > 0)
    }

    /// 手上换成最好的武器：剑，其次斧，再次镐。
    pub fn take_best_weapon(&mut self) {
        for k in [
            "iron_sword",
            "wooden_sword",
            "iron_axe",
            "bronze_axe",
            "copper_axe",
            "wooden_axe",
            "iron_pick",
        ] {
            if self.slot_of(k).is_some() {
                let _ = self.hold(k);
                return;
            }
        }
    }
}
