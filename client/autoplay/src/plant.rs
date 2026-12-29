//! 摆方块和用设备：找块空地摆下工作台、熔炉、机器，用完能带走的带走。

use crate::bot::{Bot, Stuck};
use crate::diary::Doing;
use crate::path::mid;
use crate::sources::good_tin;
use glam::Vec3;
use mw_play::casting::CastingEdit;
use mw_player::FrameInput;
use mw_world::{BlockPos, BlockRegistry};
mod weed;

/// 设备离得比这近就走过去用，更远就在身边新摆一台。
const NEARBY: f32 = 48.0;
/// 机器贵又要接电，隔得远也走回去用。
const WORTH_A_WALK: f32 = 400.0;

impl Bot {
    /// 附近已经摆好的这种设备。
    pub fn placed(&self, item: &str) -> Option<BlockPos> {
        let block = self.bindings().block_of(self.items.id(item)?)?;
        let me = self.feet();
        let cheap = matches!(
            item,
            "workbench" | "furnace" | "campfire" | "casting_bed" | "bed"
        );
        let most = if cheap { NEARBY } else { WORTH_A_WALK };
        // 走远了没载入的，按记得的来，到了再看还在不在。
        let there = |p: &BlockPos| match self.game.block(*p) {
            Some(b) => b == block,
            None => self
                .placed_as
                .get(&[p.x, p.y, p.z])
                .is_some_and(|k| k == item),
        };
        self.mine
            .iter()
            .map(|p| BlockPos::new(p[0], p[1], p[2]))
            .filter(|p| mid(*p).distance(me) < most && there(p))
            .min_by(|a, b| mid(*a).distance(me).total_cmp(&mid(*b).distance(me)))
    }

    /// 摆下的设备清单，每行一件：物品键和坐标。同一种只记最后还在的那几台。
    pub fn places(&self) -> String {
        const SKIP: [&str; 4] = ["cobble", "dirt", "torch", "bed"];
        self.placed_as
            .iter()
            .filter(|(at, k)| self.mine.contains(*at) && !SKIP.contains(&k.as_str()))
            .map(|([x, y, z], k)| format!("{k} {x} {y} {z}\n"))
            .collect()
    }

    /// 工位被挡得看不见、打不开：当它没了，下回另摆一台。返回是不是这种情况。
    pub(crate) fn write_off(&mut self, why: &str, w: &crate::know::Way) -> bool {
        if !(why.starts_with("看不见") || why.contains("没有打开窗口")) {
            return false;
        }
        let station = w.station().unwrap_or("workbench").to_owned();
        let Some(at) = self.placed(&station) else {
            return false;
        };
        self.diary
            .note(format!("{station} 用不了，另摆一台：{why}"));
        self.mine.remove(&[at.x, at.y, at.z]);
        self.placed_as.remove(&[at.x, at.y, at.z]);
        true
    }

    /// 附近能用的一台设备；没有就做一台摆在身边。
    pub fn station(&mut self, item: &str, depth: u32) -> Result<BlockPos, Stuck> {
        if let Some(at) = self.placed(item) {
            return Ok(at);
        }
        let id = self.id(item)?;
        self.bindings()
            .block_of(id)
            .ok_or_else(|| format!("{item} 摆不下去"))?;
        self.obtain(item, 1, depth + 1)?;
        self.set_near(item)
    }

    /// 在身边找个空格把 `item` 摆下，返回位置。
    pub fn set_near(&mut self, item: &str) -> Result<BlockPos, Stuck> {
        let mut why = String::new();
        self.step_onto_deck();
        for round in 0..4 {
            let me = self.cell();
            let mut spots = Vec::new();
            for x in -3i32..=3 {
                for z in -3i32..=3 {
                    for y in -1..=1 {
                        let p = me.offset([x, y, z]);
                        let open = !self.is_solid(p) && !self.is_solid(p.offset([0, 1, 0]));
                        let dry = !self.wet(p) && !self.name(p).is_empty();
                        if x.abs().max(z.abs()) >= 1
                            && (item != "bed" || self.roomy(p, x, z))
                            && !self.shades(p)
                            && !self.kept_for_trees(p)
                            && open
                            && dry
                            && self.is_solid(p.offset([0, -1, 0]))
                        {
                            spots.push((x * x + z * z + y * y, p));
                        }
                    }
                }
            }
            spots.sort_by_key(|s| (s.0, s.1.x, s.1.y, s.1.z));
            for (_, p) in spots.into_iter().take(8) {
                match self.place_at(item, p) {
                    Ok(()) => return Ok(p),
                    Err(e) => why = e,
                }
            }
            // 太挤：往旁边挖一个小室。
            let side = me.offset([[1, 0, 0], [0, 0, 1], [-1, 0, 0], [0, 0, -1]][round]);
            for p in [side.offset([0, 1, 0]), side] {
                if self.is_solid(p) {
                    let _ = self.break_cell(p);
                }
            }
            if round >= 1 {
                self.make_room(round);
            }
        }
        Err(format!("身边没有地方摆 {item}：{why}"))
    }

    /// 把 `item` 摆在 `at`，贴着已有的某个面。
    pub fn place_at(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let was = std::mem::replace(&mut self.diary.doing, Doing::Hands);
        let out = self.place_inner(item, at);
        self.diary.doing = was;
        out
    }

    /// 把 `item` 摆到 `at`，摆不成就换个站位再试。
    pub(crate) fn place_firmly(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        let mut tried = Vec::new();
        let mut why = String::new();
        for _ in 0..5 {
            self.reach_to_place_but(at, &tried)?;
            match self.place_at(item, at) {
                Ok(()) => return Ok(()),
                Err(e) => why = e,
            }
            tried.push(self.cell());
        }
        Err(why)
    }

    fn place_inner(&mut self, item: &str, at: BlockPos) -> Result<(), Stuck> {
        // 草和花占着格子会挡住准星，先拔掉。
        let here = self.name(at);
        if !self.is_solid(at) && !here.ends_with(":air") && !self.wet(at) && !here.is_empty() {
            self.break_cell(at)?;
        }
        self.weed(at)?;
        self.hold(item)?;
        let old = self.game.block(at);
        // 蹲下眼睛变低是慢慢过渡的：先蹲稳再选面、瞄准和做射线检测，免得蹲下后打偏。
        if self.sneaking {
            let mut crouch = FrameInput::default();
            crouch.movement.sneak = true;
            for _ in 0..6 {
                self.tick(crouch);
            }
        }
        let mut faces = Vec::new();
        let eye = self.eye();
        for d in crate::sense::SIDES {
            let base = at.offset(d);
            if !self.is_solid(base) {
                continue;
            }
            let n = Vec3::new(d[0] as f32, d[1] as f32, d[2] as f32);
            let face_center = mid(at) + n * 0.5;
            if (eye - face_center).dot(n) >= -0.05 {
                continue;
            }
            let point = face_center + n * 0.02;
            let dir = (point - eye).normalize_or_zero();
            if self.game.pick_far(eye, dir, 5.0) != Some([base.x, base.y, base.z]) {
                continue;
            }
            // 视线要落在朝着 `at` 的那一面上，且交点不在边缘。
            let dot = dir.dot(n);
            if dot <= 0.05 {
                continue;
            }
            let t = (face_center - eye).dot(n) / dot;
            let hit = eye + dir * t;
            if (hit - face_center).abs().max_element() > 0.45 {
                continue;
            }
            let usable = self
                .game
                .block(base)
                .is_some_and(|b| self.game.registry().is_usable(b));
            faces.push((usable, dot, base, point));
        }
        order_faces(&mut faces);
        for (_, _, base, point) in faces {
            self.aim(point);
            let deaths = self.diary.all.deaths;
            for _ in 0..3 {
                if self.diary.all.deaths > deaths {
                    return Err(format!("摆 {item} 时死了"));
                }
                if self
                    .inv
                    .held()
                    .is_none_or(|s| self.items.get(s.item).key != item)
                {
                    self.hold(item)?;
                }
                let had_before = self.have(item);
                let (mouse_delta, aimed) = self.turn_to(point);
                if !aimed {
                    let mut turn = FrameInput::default();
                    turn.movement.sneak = self.sneaking;
                    turn.mouse_delta = mouse_delta;
                    self.tick(turn);
                    continue;
                }
                let eye_now = self.eye();
                let dir_now = (point - eye_now).normalize_or_zero();
                if self.game.pick_far(eye_now, dir_now, 5.0) != Some([base.x, base.y, base.z]) {
                    break;
                }
                let mut press = FrameInput::default();
                press.movement.sneak = self.sneaking;
                press.mouse_delta = mouse_delta;
                press.use_pressed = true;
                self.tick(press);
                self.settle();
                // 流水退走也会让这格变样，要真放上了东西才算。
                let now = self.name(at);
                let filled = self.is_solid(at) || !(now.ends_with(":air") || self.wet(at));
                if filled && self.game.block(at) != old {
                    self.mine.insert([at.x, at.y, at.z]);
                    self.placed_as.insert([at.x, at.y, at.z], item.to_owned());
                    if self.diary.loud {
                        eprintln!("    摆下 {item} {at:?} 成 {}", self.name(at));
                    }
                    self.book.own(&self.items, item);
                    return Ok(());
                }
                if self.have(item) < had_before {
                    self.await_server();
                    let now = self.name(at);
                    let filled = self.is_solid(at) || !(now.ends_with(":air") || self.wet(at));
                    if filled && self.game.block(at) != old {
                        self.mine.insert([at.x, at.y, at.z]);
                        self.placed_as.insert([at.x, at.y, at.z], item.to_owned());
                        if self.diary.loud {
                            eprintln!("    摆下 {item} {at:?} 成 {}", self.name(at));
                        }
                        self.book.own(&self.items, item);
                        return Ok(());
                    }
                    return Err(format!("{item} 放偏了，未落在 {},{},{}", at.x, at.y, at.z));
                }
            }
        }
        Err(format!("{item} 摆不到 {},{},{}", at.x, at.y, at.z))
    }
}

/// 选面排序：优先点不可右键交互的支撑面，避免未蹲下时点开相邻机器窗口。
fn order_faces(faces: &mut [(bool, f32, BlockPos, Vec3)]) {
    faces.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| b.1.total_cmp(&a.1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn order_faces_prefers_non_usable_support_over_usable_machine() {
        let machine = BlockPos::new(1, 70, 0);
        let floor = BlockPos::new(0, 69, 0);
        let side = BlockPos::new(-1, 70, 0);
        let mut faces = vec![
            (true, 0.95, machine, Vec3::ZERO),
            (false, 0.50, floor, Vec3::ZERO),
            (false, 0.80, side, Vec3::ZERO),
        ];
        order_faces(&mut faces);
        let got: Vec<_> = faces.iter().map(|f| f.2).collect();
        assert_eq!(got, vec![side, floor, machine]);
    }
}
