//! 从 `walk` 拆出：`stride`、`filler`、`pillar` 等。

use super::*;
use mw_world::Coord;

impl Bot {
    pub(super) fn stride(&mut self, to: BlockPos, run: bool) -> Result<(), Stuck> {
        self.stride_inner(to, run, false)
    }

    fn stride_inner(&mut self, to: BlockPos, run: bool, tight: bool) -> Result<(), Stuck> {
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
            // 身子半宽 0.3：要往下落或原地垫脚时得站到正中，否则会搭边或蹭到邻格头顶方块（跳不起来）。
            let drop = p.y > goal.y + 0.05 || tight;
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
            if self.is_solid(self.cell().offset([0, 1, 0])) {
                return Err("头顶被方块埋住".into());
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
            input.sprint_pressed = run && on > 0.95 && self.game.hunger_view().bar > 16;
            input.movement.sprint = input.sprint_pressed;
            self.tick(input);
        }
        Err(format!("四秒走不到下一格（挡路的是 {}）", self.name(to)))
    }

    /// 这一格是不是可交互工位/容器（如工作台、熔炉、箱子），未潜行右键会打开界面。
    pub(crate) fn is_usable(&self, p: BlockPos) -> bool {
        self.game
            .block(p)
            .and_then(|b| self.game.registry().def(b))
            .is_some_and(|d| d.usable)
    }

    /// 物品键是否为可用于垫脚的实心方块（不含工具与武器）。
    pub(crate) fn is_filler_key(&self, key: &str) -> bool {
        FILLER.contains(&key)
            && self.items.id(key).is_some_and(|id| {
                self.items.get(id).tool.is_none() && self.bindings().block_of(id).is_some()
            })
    }

    /// 当前手持物是否为合法垫脚方块。
    fn holding_filler(&self) -> bool {
        self.inv
            .held()
            .is_some_and(|s| self.is_filler_key(&self.items.get(s.item).key))
    }

    /// 确保手上握着合法垫脚方块（战斗切剑后及时切回，绝不拿剑/工具垫脚）。
    fn ensure_filler(&mut self) -> Result<&'static str, Stuck> {
        let key = self.filler()?;
        if !self.holding_filler() {
            self.hold(key)?;
        }
        if !self.holding_filler() {
            let key = self.filler()?;
            self.hold(key)?;
        }
        if !self.holding_filler() {
            return Err("无法切换垫脚方块到手上".into());
        }
        Ok(key)
    }

    /// 手头能拿来垫脚的方块。
    pub fn filler(&self) -> Result<&'static str, Stuck> {
        FILLER
            .into_iter()
            .find(|k| self.free(k) > 0 && self.is_filler_key(k))
            .ok_or_else(|| "没有垫脚的方块".into())
    }

    /// 原地跳起，在脚下垫一块。
    pub(super) fn pillar(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let deaths = self.diary.all.deaths;
        self.stride_inner(at, false, true)?;
        self.tick(FrameInput::default());
        let f = self.feet();
        for p in pillar_clear_cells(f, at) {
            if self.is_solid(p) && !self.mine.contains(&[p.x, p.y, p.z]) {
                let _ = self.break_cell(p);
            }
        }
        if self.is_solid(at) || self.is_solid(at.offset([0, 1, 0])) {
            let _ = self.unbury();
            return Err("垫脚前被方块埋住".into());
        }
        // 非空气且非水的花草占格会挡住垫脚放置，先清掉。
        let cur = self.name(at);
        if !cur.is_empty() && !cur.ends_with(":air") && !self.wet(at) {
            self.break_cell(at)?;
        }
        self.ensure_filler()?;
        let sneak_use = self.is_usable(at.offset([0, -1, 0]));
        let top = mid(at.offset([0, -1, 0])) + Vec3::Y * 0.5;
        self.aim(top);
        let mut max_y = self.feet().y;
        for i in 0..40 {
            if self.diary.all.deaths > deaths {
                return Err("垫脚时死了".into());
            }
            if pillar_hazard(
                self.is_falling(at),
                self.is_solid(at),
                self.is_solid(at.offset([0, 1, 0])),
                self.is_solid(at.offset([0, 2, 0])),
                self.feet().y,
                at.y as f32,
            ) {
                let _ = self.unbury();
                return Err("垫脚时上方落沙掩埋".into());
            }
            if (i == 14 || i == 28) && pillar_head_ceiling(at.y as f32, max_y) {
                for p in pillar_clear_cells(self.feet(), at) {
                    if self.is_solid(p) && !self.mine.contains(&[p.x, p.y, p.z]) {
                        let _ = self.break_cell(p);
                    }
                }
            }
            let ready = if self.holding_filler() {
                true
            } else {
                self.ensure_filler()?;
                false
            };
            max_y = max_y.max(self.feet().y);
            let high = self.feet().y > at.y as f32 + 1.00;
            let mut input = FrameInput {
                use_pressed: ready && high,
                ..FrameInput::default()
            };
            input.movement.jump = i % 14 < 6;
            input.movement.sneak = sneak_use && high;
            input.mouse_delta = self.turn_to(top).0;
            self.tick(input);
            if self.is_solid(at) && self.cell().y > at.y {
                return Ok(());
            }
        }
        let dir = self.game.player().look.direction();
        let f = self.feet();
        let cap = pillar_clear_cells(f, at)
            .into_iter()
            .find(|&p| self.is_solid(p))
            .map_or_else(
                || self.name(at.offset([0, 2, 0])).to_owned(),
                |p| self.name(p).to_owned(),
            );
        Err(format!(
            "垫脚没成功：手里 {:?}，这格 {}，脚下 {}，头上 {cap}，脚 ({:.2},{:.2},{:.2})（最高 {max_y:.2}，准星 {:?}）",
            self.inv.held().map(|s| self.items.get(s.item).key.clone()),
            self.name(at),
            self.name(at.offset([0, -1, 0])),
            f.x, f.y, f.z,
            self.game.pick_far(self.eye(), dir, 5.0)
        ))
    }

    /// 探身到边上，贴着脚下那块的侧面往外接一块。
    pub(super) fn bridge(&mut self, from: BlockPos, at: BlockPos) -> Result<(), Stuck> {
        let deaths = self.diary.all.deaths;
        self.ensure_filler()?;
        let d = Vec3::new((at.x - from.x) as f32, 0.0, (at.z - from.z) as f32);
        let edge = mid(from).with_y(from.y as f32) + d * 0.75;
        let face = mid(from.offset([0, -1, 0])) + d * 0.5;
        for i in 0..80 {
            if self.diary.all.deaths > deaths {
                return Err("搭桥时死了".into());
            }
            if self.is_solid(self.cell().offset([0, 1, 0])) {
                let _ = self.unbury();
                return Err("搭桥时头顶被掩埋".into());
            }
            let ready = if self.holding_filler() {
                true
            } else {
                self.ensure_filler()?;
                false
            };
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
            input.use_pressed = ready && gap < 0.12 && i % 5 == 0;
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
        self.await_server();
        self.wait(DT * 4.0);
    }
}

/// 垫脚起跳时可能碰头的四角格（`at.y + 2` 层，含玩家半宽与微小偏移余量）。
fn pillar_clear_cells(f: Vec3, at: BlockPos) -> [BlockPos; 4] {
    let cs = [
        (-0.35f32, -0.35f32),
        (-0.35, 0.35),
        (0.35, -0.35),
        (0.35, 0.35),
    ];
    cs.map(|(dx, dz)| {
        BlockPos::new(
            (f.x + dx).floor() as Coord,
            at.y + 2,
            (f.z + dz).floor() as Coord,
        )
    })
}

/// 垫脚起跳最高高度远低于正常跳跃（疑遭头顶邻格顶住）。
fn pillar_head_ceiling(at_y: f32, max_y: f32) -> bool {
    max_y < at_y + 0.35
}

/// 垫脚过程中是否因落沙或顶层方块阻塞而有掩埋窒息风险。
fn pillar_hazard(falling: bool, solid: bool, head: bool, above: bool, y: f32, at_y: f32) -> bool {
    (falling && solid && y <= at_y + 0.5) || head || above
}

#[cfg(test)]
mod tests {
    use super::{pillar_clear_cells, pillar_hazard, pillar_head_ceiling};
    use glam::Vec3;
    use mw_world::BlockPos;

    #[test]
    fn pillar_helpers_detect_burial_and_neighbor_ceiling() {
        assert!(!pillar_hazard(false, false, false, false, 70.2, 70.0));
        assert!(pillar_hazard(true, true, false, false, 70.12, 70.0));
        assert!(pillar_hazard(false, false, true, false, 70.5, 70.0));
        assert!(pillar_head_ceiling(77.0, 77.20));
        assert!(!pillar_head_ceiling(77.0, 78.20));
        let cells = pillar_clear_cells(Vec3::new(3.38, 77.0, -147.86), BlockPos::new(3, 77, -148));
        assert!(cells.contains(&BlockPos::new(3, 79, -149)));
    }
}
