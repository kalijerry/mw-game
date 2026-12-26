//! 第一幕深层下矿阶梯、支洞探矿与水平步进辅助。

use super::common::{clear_cell, eat_if_hurt, is_lava, safe_tidy, solid_block_under, try_dig};
use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_player::FrameInput;
use mw_world::{BlockPos, Coord};

/// 沿安全阶梯向下挖至目标高度 `target_y`。
pub(crate) fn descend_stair(bot: &mut Bot, target_y: Coord) -> Result<(), Stuck> {
    let mut dir = 0usize;
    let mut attempts = 0u32;
    while bot.cell().y > target_y {
        if bot.late() {
            return Err(format!("下矿阶梯超时，当前 y={}", bot.cell().y));
        }
        safe_tidy(bot);
        eat_if_hurt(bot);
        super::act1_mine::make_local_stone_pick(bot);
        let [dx, dz] = cardinal(dir);
        let me = bot.cell();
        let next = me.offset([dx, -1, dz]);
        let above = me.offset([dx, 0, dz]);
        let head = me.offset([dx, 1, dz]);
        let hazard = [next, above, head, next.offset([0, -1, 0])]
            .into_iter()
            .any(|p| is_lava(bot, p));
        if hazard {
            dir = (dir + 1) % 4;
            attempts += 1;
            if attempts.is_multiple_of(4) {
                let mut h = dir;
                let _ = tunnel_one_step(bot, &mut h);
            }
            if attempts > 40 {
                return Err("四周皆为岩浆，无法继续下挖".into());
            }
            continue;
        }
        clear_cell(bot, head);
        clear_cell(bot, above);
        clear_cell(bot, next);
        let floor = next.offset([0, -1, 0]);
        if !solid_block_under(bot, floor) {
            if let Ok(brick) = super::common::hold_bridge_block(bot) {
                let _ = bot.place_at(&brick, floor);
            }
            if !solid_block_under(bot, floor) || is_lava(bot, floor) {
                dir = (dir + 1) % 4;
                attempts += 1;
                if attempts.is_multiple_of(2) {
                    let mut h = dir;
                    let _ = tunnel_one_step(bot, &mut h);
                }
                if attempts > 60 {
                    if bot.cell().y <= target_y + 8 {
                        return Ok(());
                    }
                    return Err("阶梯下挖前方悬空，无法继续".into());
                }
                continue;
            }
        }
        if step_into(bot, next) {
            attempts = 0;
        } else {
            dir = (dir + 1) % 4;
            attempts += 1;
            if attempts > 40 {
                return Err("阶梯下挖受阻".into());
            }
        }
    }
    Ok(())
}

/// 判断目标格任一相邻面是否存在岩浆（防止挖穿岩浆湖，同时不因下方深处岩浆误封路径）。
pub(crate) fn is_near_lava(bot: &Bot, at: BlockPos) -> bool {
    crate::sense::SIDES
        .into_iter()
        .any(|d| is_lava(bot, at.offset(d)))
}

/// 沿水平方向 `heading` 掘进一格 1×2 巷道；若前方遇岩浆或无法推进返回 `false`。
pub(crate) fn tunnel_one_step(bot: &mut Bot, heading: &mut usize) -> bool {
    let [dx, dz] = cardinal(*heading);
    let me = bot.cell();
    let front = me.offset([dx, 0, dz]);
    let head = me.offset([dx, 1, dz]);
    let floor = me.offset([dx, -1, dz]);
    if is_lava(bot, front) || is_lava(bot, head) || is_lava(bot, floor) || is_near_lava(bot, front)
    {
        return false;
    }
    if !try_dig(bot, head) || !try_dig(bot, front) {
        return false;
    }
    if !solid_block_under(bot, floor) {
        if bot.place_at("cobble", floor).is_err() || !solid_block_under(bot, floor) {
            return false;
        }
    }
    // 禁止踏入下方紧邻岩浆或未封底的空洞，杜绝从 y=16 坠入 y=13 岩浆池。
    if !solid_block_under(bot, floor) || is_lava(bot, floor) {
        return false;
    }
    step_into(bot, front)
}

/// 螺旋网格步进状态：每推进 `leg_len` 格转向并每隔两段递增 8 格，避免在 3 格宽巷道内反复梳挖。
pub(crate) struct TunnelPlan {
    pub(crate) heading: usize,
    pub(crate) leg_steps: u32,
    pub(crate) leg_len: u32,
    pub(crate) turns: u32,
    pub(crate) visited: std::collections::HashSet<(Coord, Coord)>,
}

impl TunnelPlan {
    pub(crate) fn new(heading: usize) -> Self {
        Self {
            heading: heading % 4,
            leg_steps: 0,
            leg_len: 16,
            turns: 0,
            visited: std::collections::HashSet::new(),
        }
    }

    pub(crate) fn advance_turn(&mut self) {
        self.heading = (self.heading + 1) % 4;
        self.leg_steps = 0;
        self.turns += 1;
        if self.turns.is_multiple_of(2) {
            self.leg_len = (self.leg_len + 8).min(64);
        }
    }

    pub(crate) fn step(&mut self, bot: &mut Bot) -> bool {
        let me = bot.cell();
        self.visited.insert((me.x, me.z));
        if self.leg_steps >= self.leg_len {
            self.advance_turn();
        }
        let order = [self.heading, (self.heading + 1) % 4, (self.heading + 3) % 4];
        for cand in order {
            let [dx, dz] = cardinal(cand);
            if self
                .visited
                .contains(&(me.x + Coord::from(dx), me.z + Coord::from(dz)))
            {
                continue;
            }
            let mut try_h = cand;
            if tunnel_one_step(bot, &mut try_h) {
                if cand != self.heading {
                    self.heading = cand;
                    self.leg_steps = 1;
                    self.turns += 1;
                    if self.turns.is_multiple_of(2) {
                        self.leg_len = (self.leg_len + 8).min(64);
                    }
                } else {
                    self.leg_steps += 1;
                }
                return true;
            }
        }
        // 邻格都访问过时，沿当前主方向脱出已挖区，绝不 180° 折返梳挖。
        let mut h = self.heading;
        if tunnel_one_step(bot, &mut h) {
            self.leg_steps += 1;
            return true;
        }
        false
    }
}

/// 在主巷道两侧各掘 3 格 1×2 支洞以合法暴露邻近岩壁（不透视未暴露矿脉），并标记为已探区域。
pub(crate) fn poke_sides_mark(
    bot: &mut Bot,
    heading: usize,
    visited: &mut std::collections::HashSet<(Coord, Coord)>,
) {
    let me = bot.cell();
    for side in [(heading + 1) % 4, (heading + 3) % 4] {
        let [dx, dz] = cardinal(side);
        for d in 1..=3 {
            let p = me.offset([dx * d, 0, dz * d]);
            let h = me.offset([dx * d, 1, dz * d]);
            if is_lava(bot, p) || is_lava(bot, h) || is_near_lava(bot, p) {
                break;
            }
            if !try_dig(bot, h) || !try_dig(bot, p) {
                break;
            }
            visited.insert((p.x, p.z));
        }
    }
}

/// 平直走入相邻格 `target`（最长 1.5 秒）。
pub(crate) fn step_into(bot: &mut Bot, target: BlockPos) -> bool {
    let goal = mid(target);
    for _ in 0..30 {
        let cur = bot.cell();
        if cur == target {
            return true;
        }
        let mouse_delta = bot.turn_to(goal.with_y(bot.eye().y)).0;
        let mut input = FrameInput {
            mouse_delta,
            ..FrameInput::default()
        };
        input.movement.forward = 1.0;
        if target.y > cur.y {
            input.movement.jump = true;
        }
        bot.tick(input);
    }
    bot.cell() == target
}

/// 遇坑或岩浆受阻时尝试向上垫一格脱离低洼处。
pub(crate) fn climb_one(bot: &mut Bot) -> bool {
    let me = bot.cell();
    clear_cell(bot, me.offset([0, 2, 0]));
    if is_lava(bot, me.offset([0, 2, 0])) || is_lava(bot, me.offset([0, 1, 0])) {
        return false;
    }
    let Ok(brick) = super::common::hold_bridge_block(bot) else {
        return false;
    };
    let floor_top = mid(me.offset([0, -1, 0])) + glam::Vec3::Y * 0.48;
    bot.aim(floor_top);
    let _ = bot.hold(&brick);
    for _ in 0..16 {
        let md = bot.turn_to(floor_top).0;
        let above = bot.feet().y >= me.y as f32 + 1.02;
        let mut inp = FrameInput {
            mouse_delta: md,
            use_pressed: above,
            ..FrameInput::default()
        };
        inp.movement.jump = true;
        bot.tick(inp);
        if above {
            bot.await_server();
            if solid_block_under(bot, me) {
                return true;
            }
        }
    }
    solid_block_under(bot, me) || bot.cell().y > me.y
}

/// 四向水平单位向量（`+X`, `+Z`, `-X`, `-Z`），相对偏移量。
pub(crate) fn cardinal(idx: usize) -> [i32; 2] {
    match idx % 4 {
        0 => [1, 0],
        1 => [0, 1],
        2 => [-1, 0],
        _ => [0, -1],
    }
}
