//! 用机器：点好配方、放料、等、取成品。全用右键，不开窗口；要指定配方时算点一下窗口。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::know::{How, Way};
use mw_items::Kind;
use mw_player::FrameInput;
use mw_world::BlockPos;

/// 加工时间按估计的几倍等，超过就算停工。
const PATIENCE: f64 = 6.0;

impl Bot {
    /// 用机器加工 `lots` 份。
    pub(crate) fn process(
        &mut self,
        station: &str,
        w: &Way,
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        // 不耗电的工位和手筛台摆下就能用。
        let at = if station == "sieve" || self.hand_run(w) {
            self.station(station, depth)?
        } else {
            self.powered(station, depth)?
        };
        self.ensure_rig_modules(station, at, depth)?;
        // 上一批的成品和余料会占住格子，让机器做成别的东西。
        self.collect(at)?;
        self.unload(at)?;
        self.choose(at, w, &w.inputs)?;
        let mut fits = lots;
        for (k, c) in &w.inputs {
            fits = fits.min(self.feed(at, k, c * lots)? / c);
        }
        if fits == 0 {
            self.unload(at)?;
            return Err(format!("{} 放不下一份 {:?} 的料", self.name(at), w.how));
        }
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        let made = self.await_batch(at, w, fits, depth);
        self.diary.doing = was;
        self.collect(at)?;
        self.unload(at)?;
        made
    }

    fn hand_run(&self, w: &Way) -> bool {
        let How::Machine(_, id) = &w.how else {
            return false;
        };
        let recipe = self.recipes.get(id);
        recipe.is_some_and(|r| matches!(r.kind, Kind::Process { energy: 0, .. }))
    }

    /// 开窗口把原料格里剩下的料拿回背包，每种算点一下。背包放不下的留在机器里。
    pub(crate) fn unload(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let rest = self.window(at).map_or_else(Vec::new, |w| w.inputs);
        if rest.iter().all(|(_, n)| *n == 0) {
            return Ok(());
        }
        self.tidy()?;
        for (key, n) in rest {
            self.withdraw(at, &key, n)?;
            self.diary.all.clicks += 1;
        }
        self.wait(0.5);
        Ok(())
    }

    pub(crate) fn await_batch(
        &mut self,
        at: BlockPos,
        w: &Way,
        lots: u32,
        depth: u32,
    ) -> Result<(), Stuck> {
        let product = self.book.product(w);
        let most = w.secs * f64::from(lots) * PATIENCE + 30.0;
        let mut spent = 0.0;
        while spent < most {
            self.wait(1.0);
            spent += 1.0;
            let shown = self.window(at);
            self.sift_if_waiting(at, shown.as_ref())?;
            let made: u32 = shown.map_or(0, |window| {
                let ours = window.outputs.iter();
                let ours = ours.filter(|(k, _)| product.as_ref() == Some(k));
                ours.map(|(_, n)| *n).sum()
            });
            if made >= w.out * lots {
                return Ok(());
            }
            if (spent as u32).is_multiple_of(20) {
                self.stoke(at, depth)?;
            }
        }
        let (why, (cables, engines)) = (self.why(at), self.grid(at));
        let mut wires: Vec<&str> = cables
            .iter()
            .chain(&engines)
            .map(|p| self.name(*p))
            .collect();
        wires.sort_unstable();
        wires.dedup();
        let what = product.unwrap_or_default();
        Err(format!(
            "{} 做 {what} 等了 {most:.0} 秒没做完：{why}（接着 {wires:?}）",
            self.name(at)
        ))
    }

    /// 把要做的配方点上。默认配方就对的不用点。
    pub(crate) fn choose(
        &mut self,
        at: BlockPos,
        w: &Way,
        inputs: &[(String, u32)],
    ) -> Result<(), Stuck> {
        let want = self.book.product(w);
        let window = self.window(at).ok_or("机器不见了")?;
        let id = window.recipes.iter().find_map(|r| {
            let fits = r.outputs.iter().any(|o| Some(&o.0) == want.as_ref())
                && r.inputs.len() == inputs.len()
                && r.inputs
                    .iter()
                    .all(|(i, _)| inputs.iter().any(|(k, _)| k == i));
            fits.then_some(r.id)
        });
        let id = id.ok_or_else(|| format!("机器上选不到 {:?}", w.how))?;
        if window.choice == Some(id) {
            return Ok(());
        }
        self.set_recipe(at, id)?;
        self.diary.all.clicks += 2;
        self.wait(0.5);
        Ok(())
    }

    /// 手持原料右键放进去，返回放进了几件。背包没有空格分不开时整叠放入，可能比 `n` 多。
    pub(crate) fn feed(&mut self, at: BlockPos, key: &str, n: u32) -> Result<u32, Stuck> {
        let before = self.have(key);
        for _ in 0..12 {
            if before - self.have(key) >= n || self.have(key) == 0 {
                break;
            }
            self.face(at)?;
            self.hold_some(key, n - (before - self.have(key)))?;
            let had = self.have(key);
            self.tap(at, false)?;
            if self.have(key) == had {
                break;
            }
        }
        match before - self.have(key) {
            0 => Err(self.refused(at, key)),
            put => Ok(put),
        }
    }

    /// 放不进去时把手上和机器里的东西一起报出来，好分清是没拿到料还是机器不收。
    fn refused(&mut self, at: BlockPos, key: &str) -> Stuck {
        let (held, name) = (self.have(key), self.name(at).to_owned());
        let state = self.window(at).map_or_else(
            || "开不出窗口".to_owned(),
            |w| {
                let choice = w
                    .choice
                    .and_then(|id| w.recipes.iter().find(|r| r.id == id));
                let product = choice.and_then(|r| r.outputs.first());
                format!(
                    "原料格 {:?}，成品格 {:?}，选着 {product:?}，停工码 {}",
                    w.inputs, w.outputs, w.reason
                )
            },
        );
        format!("{name} 不收 {key}（手上 {held}；{state}）")
    }

    /// 手上恰好拿 `n` 件：整叠比这多就先分出一叠来，没有空格就拿整叠。
    fn hold_some(&mut self, key: &str, n: u32) -> Result<(), Stuck> {
        let slot = self.slot_of(key).ok_or_else(|| format!("手上没有 {key}"))?;
        let has = self.inv.inv.get(slot).map_or(0, |s| s.count);
        match self.empty_slot() {
            Some(to) if has > n => {
                self.click_slot(slot)?;
                self.put(to, 5, n)?;
                self.click_slot(slot)?;
                self.hold_slot(to)
            }
            _ => self.hold_slot(slot),
        }
    }

    /// 空手潜行右键取成品，直到成品格空了。
    pub(crate) fn collect(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.tidy()?;
        for _ in 0..3 {
            self.face(at)?;
            self.empty_hand()?;
            // 蹲下看不见就走到紧挨着的格子再试。
            if self.tap(at, true).is_err() {
                self.beside(at)?;
                continue;
            }
            let left = self
                .window(at)
                .map_or(0, |w| w.outputs.iter().map(|(_, n)| *n).sum::<u32>());
            if left == 0 {
                return Ok(());
            }
        }
        self.face(at)?;
        self.take_outputs(at)?;
        self.settle();
        if self.window(at).is_none_or(|w| w.outputs.is_empty()) {
            return Ok(());
        }
        let free = self.inv.inv.slots().iter().filter(|s| s.is_none()).count();
        Err(format!(
            "{} 的成品取不出来，背包空 {free} 格",
            self.name(at)
        ))
    }

    /// 走到紧挨着 `at` 的一格。
    pub(crate) fn beside(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let near = move |bot: &Bot, p: BlockPos| {
            let d = (p.x - at.x).abs() + (p.z - at.z).abs();
            d == 1 && p.y == at.y && bot.stands(p)
        };
        self.go(crate::path::mid(at), &near)
    }

    fn tap(&mut self, at: BlockPos, sneak: bool) -> Result<(), Stuck> {
        let mut input = FrameInput::default();
        input.movement.sneak = sneak;
        // 蹲下眼睛会低一截，蹲稳了再瞄。
        for _ in 0..if sneak { 6 } else { 0 } {
            self.tick(input);
        }
        for _ in 0..12 {
            let point = self
                .sight_on(at)
                .ok_or_else(|| format!("看不见 {}", self.name(at)))?;
            let (mouse_delta, done) = self.turn_to(point);
            input.mouse_delta = mouse_delta;
            input.use_pressed = done;
            self.tick(input);
            if done {
                break;
            }
        }
        self.settle();
        Ok(())
    }

    /// 为需要配套柜的大机器补齐 `Control` / `Power` / `Stage` 配套块。
    /// 非大机器工位直接返回 `Ok(())`。
    pub(crate) fn ensure_rig_modules(
        &mut self,
        station: &str,
        at: BlockPos,
        depth: u32,
    ) -> Result<(), Stuck> {
        let Some(plan) = crate::rigs::plan_rig_layout(station, at) else {
            return Ok(());
        };
        for item in plan {
            if self.rig_module_present(item.item, item.pos) {
                continue;
            }
            self.obtain(item.item, 1, depth + 1)?;
            self.keep(item.item, 1);
            let res = self.place_rig_module(item.item, item.pos);
            self.release(item.item, 1);
            res?;
        }
        Ok(())
    }

    /// 检查 `pos` 是否已放置指定的配套或库网方块。
    pub(crate) fn rig_module_present(&self, item: &str, pos: BlockPos) -> bool {
        let want = crate::rigs::strip_ns(item);
        crate::rigs::strip_ns(self.name(pos)) == want
            || self
                .placed_as
                .get(&[pos.x, pos.y, pos.z])
                .is_some_and(|k| crate::rigs::strip_ns(k) == want)
    }

    /// 若 `pos` 处被占用先平整出空间，再稳定摆下指定配套或库网方块。
    pub(crate) fn place_rig_module(&mut self, item: &str, pos: BlockPos) -> Result<(), Stuck> {
        if !self.stands(pos) {
            self.level(&[pos])?;
        }
        self.place_firmly(item, pos)
    }
}
