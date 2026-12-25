//! 从 `night` 拆出：死后回去取回遗物箱里的东西。

use super::*;

impl Bot {
    /// 死过的话，天亮后回去拿遗物箱。
    pub fn fetch_grave(&mut self) {
        if self.resting || self.dark() {
            return;
        }
        let Some((at, tries)) = self.graves.pop() else {
            return;
        };
        self.resting = true;
        if let Err(e) = self.empty_grave(at) {
            self.diary.note(format!("遗物箱没拿到：{e}"));
            if tries + 1 < MOST_TRIPS {
                self.graves.push((at, tries + 1));
            }
        }
        self.resting = false;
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
