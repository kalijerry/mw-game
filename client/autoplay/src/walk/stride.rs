//! 从 `walk` 拆出：`stride`、`filler`、`pillar` 等。

use super::*;

impl Bot {
    pub(super) fn stride(&mut self, to: BlockPos, run: bool) -> Result<(), Stuck> {
        let goal = Vec3::new(to.x as f32 + 0.5, to.y as f32, to.z as f32 + 0.5);
        let deaths = self.diary.all.deaths;
        let floor = to.y.min(self.cell().y);
        let wet = self.wet(to);
        for i in 0..80 {
            if self.diary.all.deaths > deaths {
                return Err("路上死了".into());
            }
            let p = self.feet();
            let flat = (goal - p).with_y(0.0);
            // 踩空掉到更低处，原来的路已经不作数。
            if i > 6 && self.cell().y < floor && self.is_solid(self.cell().offset([0, -1, 0])) {
                return Err("踩空了".into());
            }
            // 身子半宽 0.3：要往下落时得站到正中，否则会搭在旁边那格的边上。
            let drop = p.y > goal.y + 0.05;
            let near = flat.length()
                < if drop {
                    0.12
                } else if run {
                    0.45
                } else {
                    0.25
                };
            // 在水里浮浮沉沉，高低放宽些。
            let bob = if wet { 1.1 } else { 0.6 };
            if near && (-0.6..bob).contains(&(p.y - goal.y)) {
                return Ok(());
            }
            let look = p + flat.normalize_or_zero() * 4.0 + Vec3::Y * 1.6;
            let (mouse_delta, _) = self.turn_to(look);
            let facing = self
                .game
                .player()
                .look
                .direction()
                .with_y(0.0)
                .normalize_or_zero();
            let on = facing.dot(flat.normalize_or_zero());
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            if !near {
                input.movement.forward = if drop && on < -0.7 {
                    // 往下落时冲过了头，倒着收回来。
                    -1.0
                } else if on > 0.8 {
                    (flat.length() * 4.0).clamp(0.3, if drop { 0.6 } else { 1.0 })
                } else {
                    0.0
                };
            }
            input.movement.jump = goal.y > p.y + 0.1 && (wet || flat.length() < 1.3 || i > 20);
            // 头没在水里就一直往上浮。
            input.movement.jump |= self.under_water() && goal.y > p.y - 0.5;
            // 跑步耗饱食度，自动玩家不会找吃的：只在还很饱时跑。
            input.sprint_pressed = run && on > 0.95 && self.game.hunger_view().bar > 14;
            input.movement.sprint = input.sprint_pressed;
            self.tick(input);
        }
        Err(format!("四秒走不到下一格（挡路的是 {}）", self.name(to)))
    }

    /// 手头能拿来垫脚的方块。
    pub fn filler(&self) -> Result<&'static str, Stuck> {
        FILLER
            .into_iter()
            .find(|k| self.free(k) > 0)
            .ok_or_else(|| "没有垫脚的方块".into())
    }

    /// 原地跳起，在脚下垫一块。
    pub(super) fn pillar(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.stride(at, false)?;
        self.hold(self.filler()?)?;
        self.aim(mid(at.offset([0, -1, 0])) + Vec3::Y * 0.5);
        for i in 0..40 {
            let high = self.feet().y > at.y as f32 + 1.02;
            let mut input = FrameInput {
                use_pressed: high,
                ..FrameInput::default()
            };
            input.movement.jump = i % 16 < 4;
            input.mouse_delta = self.turn_to(mid(at.offset([0, -1, 0])) + Vec3::Y * 0.5).0;
            self.tick(input);
            if self.is_solid(at) && self.cell().y > at.y {
                return Ok(());
            }
        }
        Err(format!(
            "垫脚没成功：手里 {:?}，这格 {}，头上 {}，脚高 {:.2}",
            self.inv.held().map(|s| self.items.get(s.item).key.clone()),
            self.name(at),
            self.name(at.offset([0, 2, 0])),
            self.feet().y
        ))
    }

    /// 探身到边上，贴着脚下那块的侧面往外接一块。
    pub(super) fn bridge(&mut self, from: BlockPos, at: BlockPos) -> Result<(), Stuck> {
        self.hold(self.filler()?)?;
        let d = Vec3::new((at.x - from.x) as f32, 0.0, (at.z - from.z) as f32);
        let edge = mid(from).with_y(from.y as f32) + d * 0.75;
        let face = mid(from.offset([0, -1, 0])) + d * 0.5;
        for i in 0..80 {
            let gap = (edge - self.feet()).with_y(0.0).dot(d);
            let (mouse_delta, _) = self.turn_to(face - d * 0.02);
            let mut input = FrameInput {
                mouse_delta,
                ..FrameInput::default()
            };
            input.movement.sneak = true;
            // 倒着探出去：脸朝脚下那块的侧面。
            let facing = self
                .game
                .player()
                .look
                .direction()
                .with_y(0.0)
                .normalize_or_zero()
                .dot(d);
            input.movement.forward = if gap > 0.05 { facing.signum() } else { 0.0 };
            input.use_pressed = gap < 0.12 && i % 5 == 0;
            self.tick(input);
            if self.is_solid(at) {
                return Ok(());
            }
        }
        Err("搭桥没成功".into())
    }

    /// 站着不动等一帧的倍数，给刚落地的身子稳一稳。
    pub fn settle(&mut self) {
        self.wait(DT * 4.0);
        if self.link.is_some() {
            self.await_server();
            self.wait(DT * 4.0);
        }
    }
}
