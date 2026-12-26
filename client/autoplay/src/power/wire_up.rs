//! 从 `power` 拆出：`wire_up`、`reach_to_place`、`reach_to_place_but` 等。

use super::*;

impl Bot {
    /// 在机器旁边按工位档位接上电缆（必要时加变压器）和发电机。
    pub(crate) fn wire_up(
        &mut self,
        station: &str,
        at: BlockPos,
        depth: u32,
    ) -> Result<(), Stuck> {
        let line = wire_line_for(station);
        for (i, item) in line.iter().enumerate() {
            if let Err(e) = self.obtain(item, 1, depth + 1) {
                for prev in &line[..i] {
                    self.release(prev, 1);
                }
                return Err(e);
            }
            self.keep(item, 1);
        }
        self.face(at)?;
        for d in FLAT {
            let cells: Vec<BlockPos> = (1..=line.len())
                .map(|step| at.offset([d[0] * step as i32, 0, d[2] * step as i32]))
                .collect();
            if !cells.iter().all(|p| self.stands(*p)) {
                continue;
            }
            for (item, p) in line.iter().zip(cells) {
                self.release(item, 1);
                self.reach_to_place(p)?;
                self.place_at(item, p)?;
            }
            return Ok(());
        }
        for item in &line {
            self.release(item, 1);
        }
        Err(format!("{} 旁边没地方接电", self.name(at)))
    }

    /// 走到摆得下 `at` 的地方：离得合适，而且看得见要贴的地面。
    pub(crate) fn reach_to_place(&mut self, at: BlockPos) -> Result<(), Stuck> {
        self.reach_to_place_but(at, &[])
    }

    /// 同 [`Bot::reach_to_place`]，但不站在 `not` 里的格子上。
    pub(crate) fn reach_to_place_but(
        &mut self,
        at: BlockPos,
        not: &[BlockPos],
    ) -> Result<(), Stuck> {
        let floor = at.offset([0, -1, 0]);
        let point = mid(at) - glam::Vec3::Y * 0.52;
        self.go(mid(at), &move |bot, p| {
            let eye = crate::gather::eye_at(p);
            let far = point.distance(eye);
            if !(1.6..4.2).contains(&far) || (p.x, p.z) == (at.x, at.z) || not.contains(&p) {
                return false;
            }
            let hit = bot.game.pick_far(eye, (point - eye) / far, 5.0);
            hit.is_some_and(|[x, y, z]| {
                let hit = BlockPos::new(x, y, z);
                hit == floor || !bot.is_solid(hit)
            })
        })
    }

    /// 发电机快没燃料就添一把。
    pub(crate) fn stoke(&mut self, machine: BlockPos, depth: u32) -> Result<(), Stuck> {
        self.face(machine)?;
        match self.grid(machine).1.first().copied() {
            Some(at) => self.refuel(at, depth),
            None => Ok(()),
        }
    }

    /// 给这台发电机添燃料。
    pub(crate) fn refuel(&mut self, at: BlockPos, depth: u32) -> Result<(), Stuck> {
        let Some(tank) = self.window(at).and_then(|w| w.generator) else {
            return Err("发电机不见了".into());
        };
        if tank.fuel.0 * 3 > tank.fuel.1 {
            return Ok(());
        }
        let burns: Vec<String> = tank.fuel_items.into_iter().map(|(k, _)| k).collect();
        let have = burns.iter().find(|k| self.free(k) >= FUEL / 2).cloned();
        let key = match have {
            Some(k) => k,
            None => {
                let mut keys = burns.clone();
                keys.sort_by(|a, b| self.book.cost(a).total_cmp(&self.book.cost(b)));
                let key = keys.first().ok_or("发电机没有能烧的")?.clone();
                self.obtain(&key, FUEL / 2, depth + 1)?;
                key
            }
        };
        let all = self.free(&key).clamp(1, FUEL);
        self.feed(at, &key, all).map(drop)
    }
}
