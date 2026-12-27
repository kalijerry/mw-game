//! 桶和水：找一处水面舀满，倒进取水机脚下的坑里，拆线时再舀回来。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use glam::Vec3;
use mw_player::FrameInput;
use mw_world::BlockPos;

const EMPTY: &str = "bucket";
const FULL: &str = "bucket_water";
/// 在身边找水面的半径，格。
const NEAR: i32 = 40;
/// 找不到就换个地方再看，最多走几次，每次多远。
const HOPS: i32 = 12;
const HOP: f32 = 48.0;

impl Bot {
    /// 手里备够 `n` 桶水。
    pub(super) fn fill_buckets(&mut self, n: u32) -> Result<(), Stuck> {
        if self.free(FULL) >= n {
            return Ok(());
        }
        self.obtain(EMPTY, n - self.free(FULL), 1)?;
        while self.free(FULL) < n {
            let water = self.find_water()?;
            self.scoop(water)?;
        }
        Ok(())
    }

    fn open_water(&self, p: BlockPos) -> bool {
        self.name(p) == "base:water" && self.name(p.offset([0, 1, 0])).ends_with(":air")
    }

    /// 最近的露天水面；身边没有就往远处走着找。
    fn find_water(&mut self) -> Result<BlockPos, Stuck> {
        for hop in 0..HOPS {
            let me = self.cell();
            let side = -NEAR..=NEAR;
            let found = side
                .clone()
                .flat_map(|x| side.clone().map(move |z| (x, z)))
                .flat_map(|(x, z)| (-12..=8).map(move |y| me.offset([x, y, z])))
                .filter(|&p| self.open_water(p))
                .min_by(|a, b| {
                    mid(*a)
                        .distance(self.feet())
                        .total_cmp(&mid(*b).distance(self.feet()))
                });
            if let Some(p) = found {
                return Ok(p);
            }
            let way = [Vec3::X, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Z][(hop % 4) as usize];
            let from = self.feet();
            let far = HOP * (hop / 4 + 1) as f32;
            self.go(from + way * far, &move |_, p| {
                mid(p).distance(from) > far - 8.0
            })?;
        }
        Err("附近找不到水面".into())
    }

    /// 用空桶把 `at` 的水舀起来。
    pub(super) fn scoop(&mut self, at: BlockPos) -> Result<(), Stuck> {
        let had = self.have(FULL);
        self.face_spot(at, mid(at) + Vec3::Y * 0.4, None)?;
        self.use_held(EMPTY)?;
        match self.have(FULL) > had {
            true => Ok(()),
            false => Err(format!(
                "舀不起 {} {},{},{} 的水",
                self.name(at),
                at.x,
                at.y,
                at.z
            )),
        }
    }

    /// 挖出水坑那一格。
    pub(super) fn dig_pit(&mut self, at: BlockPos) -> Result<(), Stuck> {
        if self.is_solid(at) {
            self.reach(at)?;
            self.break_cell(at)?;
        }
        Ok(())
    }

    /// 在地上挖一格坑，倒满水。
    pub(super) fn water_pit(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.dig_pit(at)?;
        if self.wet(at) {
            return Ok(());
        }
        // 对着坑壁倒，壁要和坑在同一个区块：跨区块倒水客户端会断线。
        let side = |p: BlockPos| [p.x.div_euclid(16), p.y.div_euclid(16), p.z.div_euclid(16)];
        let mut walls = crate::power::FLAT
            .into_iter()
            .filter(|d| side(at.offset(*d)) == side(at) && self.is_solid(at.offset(*d)));
        let d = walls.next().ok_or("坑四周没有能对着倒水的壁")?;
        let face = mid(at) + Vec3::new(d[0] as f32, 0.4, d[2] as f32) * 0.5;
        self.face_spot(at, face, Some(at.offset(d)))?;
        self.use_held(FULL)?;
        match self.wet(at) {
            true => Ok(()),
            false => Err(format!("水倒不进 {},{},{}", at.x, at.y, at.z)),
        }
    }

    /// 走到看得见 `point` 的地方并对准它。`at` 是要动的那一格，`wall` 是要点中的方块。
    fn face_spot(
        &mut self,
        at: BlockPos,
        point: Vec3,
        wall: Option<BlockPos>,
    ) -> Result<(), Stuck> {
        self.go(mid(at), &move |bot, p| {
            let eye = crate::gather::eye_at(p);
            let far = point.distance(eye);
            // 站在坑口以上，不为了瞄坑再挖下去。
            if !(1.2..4.0).contains(&far) || p.y <= at.y || (p.x, p.z) == (at.x, at.z) {
                return false;
            }
            let hit = bot.game.pick_far(eye, (point - eye) / far, far + 0.2);
            let hit = hit.map(|[x, y, z]| BlockPos::new(x, y, z));
            match wall {
                // 要点中坑壁朝里的那一面：视线得从坑口进去。
                Some(w) => {
                    let down = (eye.y - (at.y + 1) as f32) / (eye.y - point.y);
                    let mouth = eye + (point - eye) * down;
                    let through = BlockPos::new(mouth.x.floor() as _, at.y, mouth.z.floor() as _);
                    hit == Some(w) && through == at
                }
                None => hit.is_none_or(|h| !bot.is_solid(h)),
            }
        })?;
        self.aim(point);
        Ok(())
    }

    fn use_held(&mut self, key: &str) -> Result<(), Stuck> {
        self.hold(key)?;
        self.tick(FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        self.settle();
        self.await_server();
        Ok(())
    }
}
