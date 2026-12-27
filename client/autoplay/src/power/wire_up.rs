//! 从 `power` 拆出：`wire_up`、`reach_to_place`、`reach_to_place_but` 等。

use super::*;

impl Bot {
    /// 在机器旁边按工位档位接上电缆（必要时加变压器）和发电机。
    pub(crate) fn wire_up(&mut self, station: &str, at: BlockPos, depth: u32) -> Result<(), Stuck> {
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
            let links = self.wire_plan(station, d);
            let spot = |step: i32| at.offset([d[0] * step, 0, d[2] * step]);
            let mut cells = links.iter().flat_map(|l| {
                let base = spot(l.step);
                self.link_cells(l.item, d)
                    .into_iter()
                    .filter(|c| c[1] == 0)
                    .map(move |c| base.offset(c))
            });
            if !cells.all(|p| self.stands(p)) {
                continue;
            }
            let big = links.iter().any(|l| l.item.starts_with("transformer"));
            if big {
                // 大件要从正后方放，机器挡着视线：先挪开，大件摆完、远的在前，再放回来。
                self.uproot(at, station)?;
            }
            let mut order = links.clone();
            order.sort_by_key(|l| (!l.item.starts_with("transformer"), -l.step));
            let mut down = !big;
            for l in order {
                if !down && !l.item.starts_with("transformer") {
                    self.place_firmly(station, at)?;
                    down = true;
                }
                self.release(l.item, 1);
                let p = spot(l.step);
                if !l.item.starts_with("transformer") {
                    self.reach_to_place(p)?;
                }
                self.place_link(l.item, p, d)?;
                // 整机别的格也算自己的：走路清理时不许挖，挖掉一格整件就没了。
                for c in self.link_cells(l.item, d).into_iter().skip(1) {
                    let q = p.offset(c);
                    self.mine.insert([q.x, q.y, q.z]);
                }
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
