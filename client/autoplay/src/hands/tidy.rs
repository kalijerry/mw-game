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
            for _ in 0..6 {
                let cap = if key == "cobble" { 64 } else { 0 };
                let many =
                    self.free(key) > cap && (key == "cobble" || !self.kept.contains_key(key));
                if !many || self.chasing.iter().any(|c| c == key) {
                    break;
                }
                let Some(slot) = self.slot_of_throw(key) else {
                    break;
                };
                if !self.throw_slot(slot)? {
                    break;
                }
            }
        }
        if self.room() > 6 {
            return Ok(());
        }
        if self.room() < 6 && self.stow().is_ok() && self.room() > 6 {
            return Ok(());
        }
        // 土石丢完还是挤，箱子也用不上，就从最不值钱的一格丢起。
        // 优先保留至少 32 个垫脚方块与正在追的物品，实在全满再放开垫脚方块。
        for allow_filler in [false, true] {
            for _ in 0..12 {
                if self.room() >= 8 {
                    break;
                }
                let Some(slot) = self.cheapest(allow_filler) else {
                    break;
                };
                if !self.throw_slot(slot)? {
                    break;
                }
            }
            if self.room() >= 6 {
                break;
            }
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
        // 仅沿开阔方向后退两三步，避免为了走开又挖进石头里吸回更多杂物。
        let here = self.feet();
        let ahead = self
            .game
            .player()
            .look
            .direction()
            .with_y(0.0)
            .normalize_or(glam::Vec3::X);
        let back = -ahead;
        for _ in 0..16 {
            if (self.feet() - here).with_y(0.0).length() > 2.5 {
                break;
            }
            let next = self
                .cell()
                .offset([back.x.round() as i32, 0, back.z.round() as i32]);
            if self.is_solid(next) || self.is_solid(next.offset([0, 1, 0])) {
                break;
            }
            let (mouse_delta, _) = self.turn_to(self.eye() + back * 4.0);
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            input.movement.forward = 1.0;
            self.tick(input);
        }
        match self.empty_slot() {
            Some(_) => Ok(()),
            None => Err("背包全满，丢掉土石后仍没有空格".into()),
        }
    }

    /// 重新弄来最省事的一格：按来源表估的秒数乘件数。
    /// 工具、剑、床、留用、正在追的物品不算；除非被迫清空，否则保留至少 32 个垫脚方块。
    pub(super) fn cheapest(&self, allow_filler: bool) -> Option<usize> {
        let filler_total: u32 = crate::walk::FILLER.iter().map(|k| self.free(k)).sum();
        let worth = |i: usize| {
            let s = self.inv.inv.get(i)?;
            let def = self.items.get(s.item);
            let kept = self.kept.get(&def.key).is_some_and(|n| *n > 0);
            let chasing = self.chasing.iter().any(|k| k == &def.key);
            if protect_in_tidy(
                &def.key,
                def.tool.is_some(),
                kept,
                chasing,
                allow_filler,
                filler_total,
            ) {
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

    /// 挑选要丢弃的一格：同类多叠时优先丢最小的一叠，保住整组垫脚方块。
    fn slot_of_throw(&self, key: &str) -> Option<usize> {
        let id = self.items.id(key)?;
        self.inv
            .inv
            .slots()
            .iter()
            .enumerate()
            .filter_map(|(i, s)| Some((i, (*s)?)))
            .filter(|(_, s)| s.item == id)
            .min_by_key(|(_, s)| s.count)
            .map(|(i, _)| i)
    }

    /// 切换并丢出指定格；若因战斗/并发导致手持为空或服务端拒绝，则跳过而非中断整个里程碑。
    fn throw_slot(&mut self, slot: usize) -> Result<bool, Stuck> {
        let expected = self.inv.inv.get(slot).map(|s| s.item);
        let Some(expected) = expected else {
            return Ok(false);
        };
        self.hold_slot(slot)?;
        self.await_server();
        let Some(held) = self.inv.held() else {
            return Ok(false);
        };
        if held.item != expected || held.count == 0 {
            return Ok(false);
        }
        let aim = self.game.throw_aim();
        self.diary.all.dropped += 1;
        match self.click(Action::Throw {
            from: FROM_HELD,
            count: held.count,
            aim,
        }) {
            Ok(()) => Ok(true),
            Err(e) => {
                self.diary.note(format!("丢物品未成功：{e}"));
                Ok(false)
            }
        }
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

/// 腾背包回退丢弃时是否保护该格物品：保护工具、武器、床、留用、正在追的物品，
/// 以及（非强制清空阶段）不少于 32 个的垫脚方块。
pub(super) fn protect_in_tidy(
    key: &str,
    is_tool: bool,
    kept: bool,
    chasing: bool,
    allow_filler: bool,
    filler_total: u32,
) -> bool {
    is_tool
        || key.ends_with("_sword")
        || key == "bed"
        || kept
        || chasing
        || (!allow_filler && crate::walk::FILLER.contains(&key) && filler_total <= 32)
}

#[cfg(test)]
mod tests {
    use super::protect_in_tidy;

    #[test]
    fn protects_tools_swords_kept_chasing_and_minimum_filler() {
        assert!(protect_in_tidy("wooden_pick", true, false, false, true, 0));
        assert!(protect_in_tidy(
            "wooden_sword",
            false,
            false,
            false,
            true,
            0
        ));
        assert!(protect_in_tidy("bed", false, false, false, true, 0));
        assert!(protect_in_tidy("iron_ingot", false, true, false, true, 0));
        assert!(protect_in_tidy("log", false, false, true, true, 0));
        assert!(protect_in_tidy("cobble", false, false, false, false, 32));
        assert!(!protect_in_tidy("cobble", false, false, false, false, 64));
        assert!(!protect_in_tidy("cobble", false, false, false, true, 16));
        assert!(!protect_in_tidy(
            "flower_red",
            false,
            false,
            false,
            false,
            0
        ));
    }
}
