//! 从 `power` 拆出：`wire_up`、`reach_to_place`、`reach_to_place_but` 等。

use super::*;

/// 接电失败里只有这一种是换个地方能解决的。
pub(crate) const NO_ROOM: &str = "旁边没地方接电";

impl Bot {
    /// 把一排格子和它们头顶挖空。
    pub(crate) fn level(&mut self, row: &[BlockPos]) -> Result<(), Stuck> {
        for p in row.iter().flat_map(|p| [p.offset([0, 1, 0]), *p]) {
            if self.is_solid(p) {
                self.reach(p)?;
                self.break_cell(p)?;
            }
        }
        Ok(())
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
        let mut last_err = None;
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
            let mut placed: Vec<(&str, BlockPos)> = Vec::new();
            let mut err = None;
            for &(item, p) in &parts {
                self.release(item, 1);
                let step = if self.link_cells(item, d).len() == 1 {
                    self.reach_to_place(p)
                        .and_then(|()| self.place_link(item, p, d))
                } else {
                    self.place_link(item, p, d)
                };
                match step {
                    Ok(()) => {
                        placed.push((item, p));
                        // 整机别的格也算自己的：走路清理时不许挖，挖掉一格整件就没了。
                        for c in self.link_cells(item, d).into_iter().skip(1) {
                            let q = p.offset(c);
                            self.mine.insert([q.x, q.y, q.z]);
                        }
                    }
                    Err(e) => {
                        self.keep(item, 1);
                        err = Some(e);
                        break;
                    }
                }
            }
            if err.is_none() && big {
                if let Err(e) = self.place_firmly(station, at) {
                    err = Some(e);
                }
            }
            if err.is_none() {
                let (item, p) = near;
                self.release(item, 1);
                match self
                    .reach_to_place(p)
                    .and_then(|()| self.place_firmly(item, p))
                {
                    Ok(()) => return Ok(()),
                    Err(e) => {
                        self.keep(item, 1);
                        err = Some(e);
                    }
                }
            }
            if big {
                for item in &need {
                    self.release(item, 1);
                }
                return Err(err.unwrap_or_else(|| format!("{} {NO_ROOM}", self.name(at))));
            }
            let mut rolled_back = true;
            for (item, p) in placed.into_iter().rev() {
                if self.uproot(p, item).is_ok() {
                    self.keep(item, 1);
                } else {
                    rolled_back = false;
                }
            }
            if !rolled_back {
                for item in &need {
                    self.release(item, 1);
                }
                return Err(err.unwrap_or_else(|| format!("{} {NO_ROOM}", self.name(at))));
            }
            last_err = err;
        }
        for item in &need {
            self.release(item, 1);
        }
        Err(format_wire_failure(self.name(at), last_err.as_deref()))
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
        // 木板和木棒能量太少，攒半组也顶不了多久，代玩不拿它们当燃料。
        let burns: Vec<String> = tank
            .fuel_items
            .into_iter()
            .map(|(k, _)| k)
            .filter(|k| k != "plank" && k != "stick")
            .collect();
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
        match self.feed(at, &key, all) {
            Ok(_) => Ok(()),
            // 油箱里还有存料时添不进不算卡住，烧一会儿再添。
            Err(_) if tank.fuel.0 > 0 => Ok(()),
            Err(e) => Err(format!("{e}；油箱 {:?}，能烧 {burns:?}", tank.fuel)),
        }
    }
}

/// 四个方向都接不上电时保留最后一次摆放原因，并以 `NO_ROOM` 结尾以便上层挪机重试。
fn format_wire_failure(station_name: &str, last_place_err: Option<&str>) -> String {
    match last_place_err {
        Some(err) => format!("{err}；{station_name} {NO_ROOM}"),
        None => format!("{station_name} {NO_ROOM}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_failure_preserves_reason_and_ends_with_no_room() {
        let with_err = format_wire_failure("base:assembler", Some("cable 摆不到 -153,70,169"));
        assert!(with_err.contains("cable 摆不到 -153,70,169"), "{with_err}");
        assert!(with_err.ends_with(NO_ROOM), "{with_err}");

        let without_err = format_wire_failure("base:assembler", None);
        assert_eq!(without_err, format!("base:assembler {NO_ROOM}"));
    }
}
