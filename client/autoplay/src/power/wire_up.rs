//! 从 `power` 拆出：`wire_up`、`reach_to_place`、`reach_to_place_but` 等。

use super::*;

const NO_ROOM: &str = "旁边没地方接电";

impl Bot {
    /// 接电并添燃料，返回机器最后所在的格。四面都摆不下接线（坑里、台边、被自家东西围住）
    /// 就把机器拆起来换个宽敞处再接，不然以后每次用它都卡在同一处。
    pub(crate) fn wire_or_move(
        &mut self,
        station: &str,
        at: BlockPos,
        depth: u32,
    ) -> Result<BlockPos, Stuck> {
        let at = match self.wire_up(station, at, depth) {
            Ok(()) => at,
            Err(e) if e.ends_with(NO_ROOM) => {
                self.uproot(at, station)?;
                self.keep(station, 1);
                let to = self.set_with_room(station);
                self.release(station, 1);
                let to = to?;
                self.wire_up(station, to, depth)?;
                to
            }
            Err(e) => return Err(e),
        };
        self.stoke(at, depth)?;
        Ok(at)
    }

    /// 在机器旁边按工位档位接上电缆（必要时加变压器）和发电机。
    pub(crate) fn wire_up(&mut self, station: &str, at: BlockPos, depth: u32) -> Result<(), Stuck> {
        let line = wire_line_for(station);
        let mut need = line.clone();
        for item in &line {
            if is_transformer_name(item) {
                need.extend(crate::rigs::required_module_keys(item));
            }
        }
        for (i, item) in need.iter().enumerate() {
            if let Err(e) = self.obtain(item, 1, depth + 1) {
                for prev in &need[..i] {
                    self.release(prev, 1);
                }
                return Err(e);
            }
            self.keep(item, 1);
        }
        self.face(at)?;
        for d in FLAT {
            let links = self.wire_plan(station, d);
            let spot = |step: i32| at.offset([d[0] * step, 0, d[2] * step]);
            let mut parts: Vec<(&str, BlockPos)> =
                links.iter().map(|l| (l.item, spot(l.step))).collect();
            // 远的先摆：整机要从正后方放，它和机器之间还不能有东西。
            // 紧挨机器的那节电缆留到机器放回去以后，不然它挡着放机器的视线。
            parts.reverse();
            let near = parts.pop().ok_or("接线是空的")?;
            for l in &links {
                parts.extend(self.companion_spots(l.item, spot(l.step), d));
            }
            let mut cells = parts.iter().chain([&near]).flat_map(|&(item, base)| {
                self.link_cells(item, d)
                    .into_iter()
                    .filter(|c| c[1] == 0)
                    .map(move |c| base.offset(c))
            });
            if !cells.all(|p| p == at || self.stands(p)) {
                continue;
            }
            let big = links.iter().any(|l| l.item.starts_with("transformer"));
            if big {
                // 机器挡着视线：先挪开，接线摆完再放回来。
                self.uproot(at, station)?;
            }
            for &(item, p) in &parts {
                self.release(item, 1);
                if self.link_cells(item, d).len() == 1 {
                    self.reach_to_place(p)?;
                }
                self.place_link(item, p, d)?;
                // 整机别的格也算自己的：走路清理时不许挖，挖掉一格整件就没了。
                for c in self.link_cells(item, d).into_iter().skip(1) {
                    let q = p.offset(c);
                    self.mine.insert([q.x, q.y, q.z]);
                }
            }
            if big {
                self.place_firmly(station, at)?;
            }
            let (item, p) = near;
            self.release(item, 1);
            self.reach_to_place(p)?;
            self.place_firmly(item, p)?;
            return Ok(());
        }
        for item in &need {
            self.release(item, 1);
        }
        Err(format!("{} {NO_ROOM}", self.name(at)))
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
        for at in self.grid(machine).1 {
            // 并排的发电机隔着别的方块瞄不准，先挨过去。
            if self.beside(at).is_err() {
                self.face(at)?;
            }
            self.refuel(at, depth)?;
        }
        Ok(())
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
