//! 从 `make` 拆出：`craft`、`open`、`boxed` 等。

use super::*;

/// 容器操作：0 取出，4 从光标放下。
pub fn boxed(at: BlockPos, kind: u8, slot: usize, count: u32) -> Action {
    Action::Container {
        pos: [at.x, at.y, at.z],
        op: ContainerOp {
            kind,
            slot: slot as u16,
            count,
        },
    }
}

/// 配方摊到行宽 3 的合成格上，每格放什么。
pub(super) fn layout(r: &Recipe) -> Vec<(usize, mw_items::ItemId)> {
    match &r.kind {
        Kind::Shaped { w, cells, .. } => cells
            .iter()
            .enumerate()
            .filter_map(|(i, c)| Some((i / w * 3 + i % w, (*c)?)))
            .collect(),
        Kind::Shapeless(items) => {
            let w = if r.station == "hand" { 2 } else { 3 };
            items
                .iter()
                .enumerate()
                .map(|(i, id)| (i / w * 3 + i % w, *id))
                .collect()
        }
        Kind::Process { .. } => Vec::new(),
    }
}

impl Bot {
    /// 在随身合成格或工作台上做 `lots` 份。摆料时背包和服务端对不上会被拒，收拾干净再摆一次。
    pub(crate) fn craft(&mut self, id: &str, lots: u32, depth: u32) -> Result<(), Stuck> {
        match self.craft_once(id, lots, depth) {
            Err(why) if why.contains("操作被拒") => {
                self.wait(2.0);
                self.stow_cursor()?;
                self.craft_once(id, lots, depth)
            }
            out => out,
        }
    }

    /// 光标上还拿着东西就放回一个空格。
    fn stow_cursor(&mut self) -> Result<(), Stuck> {
        if self.inv.cursor.0.is_none() {
            return Ok(());
        }
        match self.inv.inv.slots().iter().position(Option::is_none) {
            Some(slot) => self.click_slot(slot),
            None => Ok(()),
        }
    }

    fn craft_once(&mut self, id: &str, lots: u32, depth: u32) -> Result<(), Stuck> {
        let recipe = self
            .recipes
            .get(id)
            .cloned()
            .ok_or_else(|| format!("没有配方 {id}"))?;
        let cells = layout(&recipe);
        let small = recipe.station == "hand";
        let bench = if small {
            None
        } else {
            Some(self.station("workbench", depth)?)
        };
        if let Some(at) = bench {
            self.open(at, |o| o.bench)?;
        }
        // 上次做到一半留在合成格里的料先收回来。
        self.click(inv(7, 0, 0, 0))?;
        self.tidy()?;
        for (slot, item) in cells {
            let mut left = lots;
            while left > 0 {
                let key = self.items.get(item).key.clone();
                let from = self
                    .slot_of(&key)
                    .ok_or_else(|| format!("合成时少了 {key}"))?;
                let there = self.inv.inv.get(from).map_or(0, |s| s.count).min(left);
                self.click_slot(from)?;
                self.put(slot, 4, there)?;
                if self.inv.cursor.0.is_some() {
                    self.click_slot(from)?;
                }
                left -= there;
            }
        }
        let dim = if small { 2 } else { 3 };
        let made = self.click(Action::Craft { dim, mode: 1 });
        self.click(inv(7, 0, 0, 0))?;
        made.map_err(|e| format!("做 {id}：{e}"))
    }

    /// 右键打开一个窗口，`is` 核对开的是不是要的那个。
    pub fn open(
        &mut self,
        at: BlockPos,
        is: fn(&mw_play::FrameOutput) -> bool,
    ) -> Result<(), Stuck> {
        self.face(at)?;
        self.settle();
        let deaths = self.diary.all.deaths;
        self.empty_hand()?;
        if self.sight_on(at).is_none() {
            return Err(format!("看不见 {}", self.name(at)));
        }
        for _ in 0..5 {
            if self.diary.all.deaths > deaths {
                return Err("开窗口时死了".into());
            }
            let Some(point) = self.sight_on(at) else {
                break;
            };
            self.aim(point);
            let look_dir = self.game.player().look.direction();
            if self.game.pick_far(self.eye(), look_dir, 5.0) != Some([at.x, at.y, at.z]) {
                self.settle();
                continue;
            }
            let (mouse_delta, done) = self.turn_to(point);
            self.tick(FrameInput {
                mouse_delta,
                use_pressed: done,
                ..FrameInput::default()
            });
            if done && self.last.as_ref().is_some_and(is) {
                self.await_box();
                return Ok(());
            }
            self.settle();
        }
        let dir = self.game.player().look.direction();
        Err(format!(
            "右键 {} 没有打开窗口（{},{},{}），准星落在 {:?}，手里 {:?}，提示 {:?}",
            self.name(at),
            at.x,
            at.y,
            at.z,
            self.game.pick_far(self.eye(), dir, 5.0),
            self.inv.held().map(|s| self.items.get(s.item).key.clone()),
            self.last.as_ref().map(|o| o.notices.clone())
        ))
    }
}
