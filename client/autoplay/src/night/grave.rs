//! 从 `night` 拆出：死后回去取回遗物箱里的东西。

use super::*;
use mw_world::BlockRegistry;

impl Bot {
    /// 死过的话，天亮后回去拿遗物箱；若附近有岩浆或连续死于岩浆≥2次则放弃继续发育。
    pub fn fetch_grave(&mut self) {
        if self.resting || self.dark() {
            return;
        }
        if self.lava_deaths >= 2 {
            if !self.graves.is_empty() {
                self.diary.note("连续死于岩浆，清空待取遗物箱");
                self.graves.clear();
            }
            return;
        }
        let cur_dim = self.game.active_dimension_slug().to_owned();
        let Some(idx) = self.graves.iter().rposition(|(d, _, _)| d == &cur_dim) else {
            return;
        };
        let (dim, at, tries) = self.graves.remove(idx);
        if self.grave_near_lava(at) {
            self.diary
                .note(format!("遗物箱附近有岩浆，放弃 {},{},{}", at.x, at.y, at.z));
            return;
        }
        self.resting = true;
        if let Err(e) = self.empty_grave(at) {
            self.diary.note(format!("遗物箱没拿到：{e}"));
            if self.lava_deaths < 2 && !self.grave_near_lava(at) && tries + 1 < MOST_TRIPS {
                self.graves.push((dim, at, tries + 1));
            } else if self.grave_near_lava(at) {
                self.diary.note(format!(
                    "遗物箱附近有岩浆，不再重试 {},{},{}",
                    at.x, at.y, at.z
                ));
            }
        }
        self.resting = false;
    }

    /// 检查遗物箱周围 2 格立方范围内是否存在岩浆方块。
    pub(crate) fn grave_near_lava(&self, at: BlockPos) -> bool {
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let p = at.offset([dx, dy, dz]);
                    if self
                        .game
                        .block(p)
                        .and_then(|id| self.game.registry().def(id))
                        .is_some_and(|d| d.liquid && d.name.contains("lava"))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn empty_grave(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let deaths = self.diary.all.deaths;
        let _ = self.tidy();
        self.open(at, |o| o.chest.is_some())?;
        let full = |s: &mut Self| {
            let chest = s.game.chest_at(at)?;
            let chest = chest.read().unwrap_or_else(|e| e.into_inner());
            let slots = chest.slots().iter().enumerate();
            Some(
                slots
                    .filter_map(|(i, s)| Some((i, (*s)?.count)))
                    .collect::<Vec<_>>(),
            )
        };
        let mut took = 0u32;
        for (slot, count) in full(self).ok_or("遗物箱不见了")? {
            if self.diary.all.deaths > deaths {
                return Err("取遗物箱时死了".into());
            }
            if self.eye().distance(crate::path::mid(at)) > 4.2 {
                self.open(at, |o| o.chest.is_some())?;
            }
            match self.click(boxed(at, 0, slot, count)) {
                Ok(()) => took += 1,
                Err(e) if e.contains("放不下") && took > 0 => return Ok(()),
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
}
