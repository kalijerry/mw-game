//! 过夜和收尸：天黑了睡觉或者躲进地里，死了回去把遗物箱里的东西拿回来。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::make::boxed;
use mw_world::{BlockPos, ToolKind};
mod grave;

/// 下矿带几根原木。
const SPARE_WOOD: u32 = 6;
/// 出门必带。
const KIT: [&str; 2] = ["wooden_sword", "bed"];
/// 没有床时靠着它过夜。
const FIRE: &str = "campfire";

/// 遗物箱去取几次还拿不到就算了。
const MOST_TRIPS: u32 = 3;

impl Bot {
    /// 现在是不是夜里。
    pub fn dark(&self) -> bool {
        self.game.environment_view().is_night
    }

    /// 头顶有土石盖着（或已深入地下 `y <= 58`）。树叶不算。
    pub fn covered(&self) -> bool {
        let c = self.cell();
        if c.y <= 58 {
            return true;
        }
        (1..=60).any(|dy| {
            let p = c.offset([0, dy, 0]);
            self.is_solid(p) && !self.name(p).contains("leaves")
        })
    }

    /// 天黑时还在地面上，就先把夜过了再说。过不去也不拦着，照旧赶路。
    pub fn mind_night(&mut self) {
        if self.skip_night_wait || self.resting || !self.dark() || self.covered() {
            return;
        }
        self.resting = true;
        let chasing = std::mem::take(&mut self.chasing);
        let kept = self.kept.clone();
        let held: Vec<_> = kept.keys().map(|k| (k.clone(), self.have(k))).collect();
        for (k, n) in held {
            self.kept.entry(k).and_modify(|v| *v = n.min(*v));
        }
        let was = std::mem::replace(&mut self.diary.doing, Doing::Wait);
        if let Err(e) = self.sleep() {
            self.diary.note(format!("没能睡觉：{e}"));
            if let Err(e) = self.dig_in() {
                self.diary.note(format!("没能躲进地里：{e}"));
            }
        }
        self.diary.doing = was;
        self.chasing = chasing;
        self.kept = kept;
        self.resting = false;
    }

    /// `at` 处是否仍是可睡的床或篝火。
    fn is_sleep_spot(&self, at: BlockPos) -> bool {
        let name = self.name(at);
        let key = name.rsplit(':').next().unwrap_or(name);
        key == "bed" || key == "bed_head" || key == "campfire" || key.starts_with("campfire_")
    }

    /// 床占两格，床头朝背对人的方向伸出去，那一格也得空着、底下实、不是水且已载入。
    pub(crate) fn roomy(&self, p: BlockPos, x: i32, z: i32) -> bool {
        let out = if x.abs() >= z.abs() {
            [x.signum(), 0, 0]
        } else {
            [0, 0, z.signum()]
        };
        let head = p.offset(out);
        !self.is_solid(head)
            && !self.wet(head)
            && !self.name(head).is_empty()
            && self.is_solid(head.offset([0, -1, 0]))
    }

    /// 对准床或篝火发一次右键睡觉请求，并等待服务端处理完毕。
    fn use_sleep_spot(&mut self, spot: BlockPos) -> Result<(), Stuck> {
        self.face(spot)?;
        let point = self
            .sight_on(spot)
            .ok_or_else(|| format!("看不见 {}", self.name(spot)))?;
        self.empty_hand()?;
        self.aim(point);
        let dir = (point - self.eye()).normalize_or_zero();
        if self.game.pick_far(self.eye(), dir, 5.0) != Some([spot.x, spot.y, spot.z]) {
            return Err("准星没对准过夜点".into());
        }
        let (mouse_delta, done) = self.turn_to(point);
        let told_before = self.link.net.told.len();
        self.tick(mw_player::FrameInput {
            mouse_delta,
            use_pressed: done,
            ..mw_player::FrameInput::default()
        });
        if !done {
            return Err("转身未对准过夜点".into());
        }
        self.await_server();
        // 虚拟时钟推进极快：发完睡觉后给服务端环境广播留一点墙钟时间，避免误判未睡着而挖洞干等整夜。
        for _ in 0..120 {
            if !self.dark() {
                break;
            }
            self.raw_frame(&mw_player::FrameInput::default(), 0.0);
            std::thread::sleep(std::time::Duration::from_millis(25));
        }
        if self.dark() {
            if self.link.net.told.len() > told_before {
                let said = self.link.net.told[told_before..].join("；");
                return Err(format!("服务端回复：{said}"));
            }
            let dist = self.eye().distance(crate::path::mid(spot));
            return Err(format!(
                "等待服务端跳夜超时（{}，距离 {dist:.2}m，无回复）",
                self.name(spot)
            ));
        }
        Ok(())
    }

    /// 摆下床或篝火，睡到天亮，再收走。没有床就靠着火睡，火现做也便宜。
    fn sleep(&mut self) -> Result<(), Stuck> {
        let deaths = self.diary.all.deaths;
        // 床要两格平地，摆不开就改靠篝火过夜。
        let bed = if self.slot_of("bed").is_some() {
            self.set_near("bed").ok()
        } else {
            None
        };
        if self.diary.all.deaths > deaths {
            return Err("过夜时死了".into());
        }
        let (item, spot) = match bed {
            Some(spot) => ("bed", spot),
            None => {
                if self.slot_of(FIRE).is_none() {
                    self.get(FIRE, 1)?;
                }
                if self.diary.all.deaths > deaths {
                    return Err("过夜时死了".into());
                }
                (FIRE, self.set_near(FIRE)?)
            }
        };
        let mut slept = false;
        let mut last_err = String::new();
        for _ in 0..2 {
            if self.diary.all.deaths > deaths || !self.is_sleep_spot(spot) {
                break;
            }
            if !self.dark() {
                slept = true;
                break;
            }
            match self.use_sleep_spot(spot) {
                Ok(()) => slept = !self.dark(),
                Err(e) => {
                    let rejected = e.starts_with("服务端回复：");
                    last_err = e;
                    if rejected {
                        break;
                    }
                }
            }
            if !slept {
                self.wait(0.3);
                slept = !self.dark();
            }
            if slept {
                break;
            }
        }
        if self.diary.all.deaths > deaths {
            return Err("过夜时死了".into());
        }
        if self.is_sleep_spot(spot) {
            let had = self.have(item);
            // 半路被怪打断就再拆一次，家当可不能丢下。
            if self.break_cell(spot).is_err() {
                self.face(spot)?;
                self.break_cell(spot)?;
            }
            self.pick_up(item, had);
        }
        if slept {
            Ok(())
        } else if last_err.is_empty() {
            Err(format!("右键 {item} 没睡着（过夜点已消失或被中断）"))
        } else {
            Err(format!("右键 {item} 没睡着：{last_err}"))
        }
    }

    /// 往下挖三格，封上头顶，等天亮。
    fn dig_in(&mut self) -> Result<(), Stuck> {
        let deaths = self.diary.all.deaths;
        for _ in 0..3 {
            if self.diary.all.deaths > deaths {
                return Err("躲进地里时死了".into());
            }
            let below = self.cell().offset([0, -1, 0]);
            self.go(crate::path::mid(below), &move |_, p| p.y <= below.y)?;
        }
        let lid = self.cell().offset([0, 2, 0]);
        if !self.is_solid(lid) {
            let brick = self.filler()?;
            self.place_at(brick, lid)?;
            self.mine.remove(&[lid.x, lid.y, lid.z]);
        }
        self.diary.note("没睡成，在地里干等天亮");
        while self.dark() {
            if self.diary.all.deaths > deaths {
                return Err("在地里等天亮时死了".into());
            }
            self.eat_if_needed();
            self.wait(1.0);
        }
        Ok(())
    }

    /// 眼下最好找的原木。
    fn nearest_wood(&mut self) -> &'static str {
        let me = self.feet();
        let mut best = (f32::INFINITY, "log");
        for k in ["log", "log_birch", "log_pine", "log_redwood"] {
            let Some(b) = self.items.id(k).and_then(|i| self.bindings().block_of(i)) else {
                continue;
            };
            let Some(at) = self.sense.known(&self.game, b, me, 1).first().copied() else {
                continue;
            };
            let far = crate::path::mid(at).distance(me);
            if far < best.0 {
                best = (far, k);
            }
        }
        best.1
    }

    /// 备齐出门的家当：镐、剑、床。死后东西没了也靠它从头再来。
    pub fn kit(&mut self) {
        if self.resting || self.kitting {
            return;
        }
        self.kitting = true;
        let chasing = std::mem::take(&mut self.chasing);
        // 已经留给别的目标、手里也确实有的料不动；死后丢了的不必先补。
        let kept = self.kept.clone();
        let held: Vec<_> = kept.keys().map(|k| (k.clone(), self.have(k))).collect();
        for (k, n) in held {
            self.kept.entry(k).and_modify(|v| *v = n.min(*v));
        }
        let mut lack = Vec::new();
        if self.best_tool(ToolKind::Pickaxe).is_none() {
            let pick = if self.have("iron_ingot") >= 3 {
                "iron_pick"
            } else if self.have("ingot_bronze") >= 3 {
                "bronze_pick"
            } else if self.have("copper_ingot") >= 3 {
                "copper_pick"
            } else {
                "wooden_pick"
            };
            lack.extend(self.get(pick, 1).err());
        }
        // 下矿带够木头，镐断了就地再做，不用爬回地面砍树。
        if ["log", "log_birch", "log_pine", "log_redwood"]
            .iter()
            .map(|k| self.have(k))
            .sum::<u32>()
            < SPARE_WOOD
        {
            let wood = self.nearest_wood();
            lack.extend(self.get(wood, SPARE_WOOD).err());
        }
        for k in KIT {
            if k != "wooden_sword" || !self.armed() {
                lack.extend(self.get(k, 1).err());
            }
        }
        if self.best_food().is_none() && self.items.id("berry").is_some() {
            let _ = self.get("berry", 1);
        }
        for e in lack {
            self.diary.note(format!("家当没备齐：{e}"));
        }
        self.chasing = chasing;
        self.kept = kept;
        self.kitting = false;
    }
}
