//! 给机器接电：挑摆得开的地方，接电缆和发电机，添燃料。

use crate::bot::{Bot, Stuck};
use crate::path::mid;
use mw_world::BlockPos;
mod stepup;
pub(crate) mod tier;
mod wire_up;

pub(crate) use tier::{cable_for_tier, generator_for_tier, station_tier, wire_line_for};

/// 一次最多给发电机添几件燃料。
const FUEL: u32 = 24;

/// 水平四邻。
pub(crate) const FLAT: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

fn is_tiered(key: &str, prefix: &str) -> bool {
    key.strip_prefix(prefix)
        .is_some_and(|rest| !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit()))
}

/// 判断方块名是否为电缆（`cable` 或 `cable_t0..=cable_t9`）。
pub(crate) fn is_cable_name(name: &str) -> bool {
    let key = crate::rigs::strip_ns(name);
    key == "cable" || is_tiered(key, "cable_t")
}

/// 判断方块名是否为变压器（`transformer_t1..`）。
fn is_transformer_name(name: &str) -> bool {
    is_tiered(crate::rigs::strip_ns(name), "transformer_t")
}

/// 判断方块名是否为固体燃料发电机（`generator` 或 `generator_t0..=generator_t9`）。
pub(crate) fn is_generator_name(name: &str) -> bool {
    let key = crate::rigs::strip_ns(name);
    key == "generator" || is_tiered(key, "generator_t")
}

impl Bot {
    /// 一台有动力的机器；没有就新摆，动力也一起配上。
    pub(crate) fn powered(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
        // 已靠风机带动的机器直接沿用，切电网阶段不再重复接电缆和发电机。
        if let Some(at) = self.placed(station) {
            if self.has_wind(at) {
                return Ok(at);
            }
        }
        if self.windy(station) {
            return self.blown(station, depth);
        }
        let at = match self.placed(station) {
            Some(at) => at,
            None => {
                self.obtain(station, 1, depth + 1)?;
                self.keep(station, 1);
                let spot = self.wired_spot(station, depth);
                self.release(station, 1);
                match spot? {
                    Some(p) => {
                        self.reach_to_place(p)?;
                        self.place_at(station, p)?;
                        p
                    }
                    None => self.set_with_room(station)?,
                }
            }
        };
        let (cables, engines) = self.grid(at);
        let mut at = at;
        if cables.is_empty() {
            if let Err(e) = self.wire_up(station, at, depth) {
                // 缺接线的料和地方窄不是一回事：拆机器也变不出料。
                if !e.ends_with(wire_up::NO_ROOM) {
                    return Err(e);
                }
                // 旁边摆满了接不上电：拆了换个宽敞处。
                self.uproot(at, station)?;
                at = self.set_with_room(station)?;
                self.wire_up(station, at, depth)?;
            }
        } else if engines.is_empty() {
            self.add_engine(station, &cables, depth)?;
        }
        self.stoke(at, depth)?;
        Ok(at)
    }

    /// 由风机带动的机器。
    fn blown(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
        if let Some(at) = self.placed(station) {
            self.face(at)?;
            if self.has_wind(at) || !self.grid(at).1.is_empty() {
                return Ok(at);
            }
            if FLAT.iter().any(|d| self.takes_wind(at.offset(*d), at)) {
                self.add_wind(at, depth)?;
                return Ok(at);
            }
            self.uproot(at, station)?;
        }
        self.obtain(station, 1, depth + 1)?;
        self.keep(station, 1);
        let at = self.set_in_wind(station, depth);
        self.release(station, 1);
        at
    }

    /// 备好风机，到露天处把机器和风机一起摆下；这处摆不成就拆了换一处。
    fn set_in_wind(&mut self, station: &str, depth: u32) -> Result<BlockPos, Stuck> {
        let mut why = String::new();
        for _ in 0..3 {
            self.obtain("wind_hub", 1, depth + 1)?;
            self.seek_yard()?;
            let at = self.set_with_room(station)?;
            match self.add_wind(at, depth) {
                Ok(()) => return Ok(at),
                Err(e) => why = e,
            }
            self.uproot(at, station)?;
            let from = self.feet();
            self.go(from + glam::Vec3::X * 12.0, &move |_, p| {
                mid(p).distance(from) > 8.0
            })?;
        }
        Err(why)
    }

    /// 摆第一台机器：挑一处旁边还放得下电缆和发电机的平地，没有就平整出一条三格的来。
    fn set_with_room(&mut self, station: &str) -> Result<BlockPos, Stuck> {
        self.step_onto_deck();
        let windy = self.windy(station);
        for tidy_up in [false, true] {
            let me = self.cell();
            let near = (-5i32..=5).flat_map(|x| (-5i32..=5).map(move |z| (x * x + z * z, x, z)));
            let mut near: Vec<_> = near.filter(|n| n.0 > 2).collect();
            near.sort_unstable();
            for (_, x, z) in near {
                for (y, d) in [0, 1, -1].into_iter().flat_map(|y| FLAT.map(|d| (y, d))) {
                    let at = me.offset([x, y, z]);
                    let row = [at, at.offset(d), at.offset(d).offset(d)];
                    let floor = row.iter().all(|p| self.is_solid(p.offset([0, -1, 0])));
                    let ours = |p: &BlockPos| self.mine.contains(&[p.x, p.y, p.z]);
                    let wet = row.iter().any(|p| self.wet(*p));
                    if !floor
                        || wet
                        || row.iter().any(ours)
                        || row.iter().any(|p| self.kept_for_trees(*p))
                        || row.contains(&me)
                        || self.shades(at)
                    {
                        continue;
                    }
                    if windy && !(self.open_sky(at) && self.takes_wind(row[1], at)) {
                        continue;
                    }
                    if !tidy_up && !row.iter().all(|p| self.stands(*p)) {
                        continue;
                    }
                    if self.level(&row).is_ok()
                        && self.reach_to_place(at).is_ok()
                        && self.place_at(station, at).is_ok()
                    {
                        return Ok(at);
                    }
                }
            }
        }
        self.set_near(station)
    }

    /// 顺着电缆摸一遍，返回这台机器连着的电缆和发电机（兼容 `cable_t*` 与 `generator_t*`）。
    pub(crate) fn grid(&self, at: BlockPos) -> (Vec<BlockPos>, Vec<BlockPos>) {
        let (mut cables, mut engines) = (Vec::<BlockPos>::new(), Vec::new());
        let mut next = vec![at];
        let mut seen = Vec::new();
        while let Some(p) = next.pop() {
            // 变压器只靠电缆连别的东西：从它身上只走向电缆。
            let through = is_transformer_name(self.name(self.game.machine_home(p)));
            for q in FLAT.iter().map(|d| p.offset(*d)) {
                // 整机的占位格按主格认。
                let other = self.game.machine_home(q);
                let name = self.name(other);
                if is_cable_name(name) && !cables.contains(&q) {
                    cables.push(q);
                    next.push(q);
                } else if is_transformer_name(name) && !through && !seen.contains(&other) {
                    // 变压器把两档电缆连起来，穿过去才找得到低压侧的发电机。
                    // 整机中间可能有空格，不能靠相邻摸过去，占的格子一次全收。
                    seen.push(other);
                    next.extend(self.body_cells(other));
                } else if p != at && !through && is_generator_name(name) && !engines.contains(&q) {
                    engines.push(q);
                }
            }
        }
        (cables, engines)
    }

    /// 是否已经摆下或持有可供电网复用的固体燃料发电机。
    pub(crate) fn has_grid_power(&self) -> bool {
        self.placed_as.values().any(|k| is_generator_name(k))
            || self
                .mine
                .iter()
                .any(|p| is_generator_name(self.name(BlockPos::new(p[0], p[1], p[2]))))
            || self.free("generator") > 0
            || self.free("generator_t2") > 0
    }

    /// 有电缆没发电机：在电缆边上补一台对应档位的发电机。
    fn add_engine(&mut self, station: &str, cables: &[BlockPos], depth: u32) -> Result<(), Stuck> {
        let engine = generator_for_tier(station_tier(station));
        self.obtain(engine, 1, depth + 1)?;
        let spots = cables.iter().flat_map(|c| FLAT.map(|d| c.offset(d)));
        for p in spots.collect::<Vec<_>>() {
            if self.stands(p) && self.reach_to_place(p).is_ok() && self.place_at(engine, p).is_ok()
            {
                return Ok(());
            }
        }
        Err("电缆边上没地方摆发电机".into())
    }

    /// 对应档位电缆旁边还能摆机器的空格；电缆周围满了就再接一节。
    fn wired_spot(&mut self, station: &str, depth: u32) -> Result<Option<BlockPos>, Stuck> {
        let cable_item = cable_for_tier(station_tier(station));
        let same_tier = |name: &str| {
            let key = crate::rigs::strip_ns(name);
            key == cable_item || (cable_item == "cable" && key == "cable_t1")
        };
        for _ in 0..4 {
            let Some(cable) = self.placed(cable_item).or_else(|| {
                self.mine
                    .iter()
                    .map(|p| BlockPos::new(p[0], p[1], p[2]))
                    .find(|p| same_tier(self.name(*p)))
            }) else {
                return Ok(None);
            };
            let near: Vec<BlockPos> = self
                .mine
                .iter()
                .map(|p| BlockPos::new(p[0], p[1], p[2]))
                .filter(|p| same_tier(self.name(*p)) && mid(*p).distance(mid(cable)) < 12.0)
                .collect();
            let free: Vec<BlockPos> = near
                .iter()
                .flat_map(|c| FLAT.iter().map(move |d| c.offset(*d)))
                .filter(|p| self.stands(*p) && !self.kept_for_trees(*p))
                .collect();
            // 留一格给下一节电缆。
            if free.len() > 1 {
                return Ok(free.first().copied());
            }
            let Some(p) = free.first().copied() else {
                return Ok(None);
            };
            self.obtain(cable_item, 1, depth + 1)?;
            self.place_firmly(cable_item, p)?;
        }
        Ok(None)
    }

    /// 空的、能站住一台机器。
    pub(crate) fn stands(&self, p: BlockPos) -> bool {
        !self.is_solid(p)
            && self.is_solid(p.offset([0, -1, 0]))
            && !self.is_solid(p.offset([0, 1, 0]))
            && !self.wet(p)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_base_and_tiered_cables_and_generators_only() {
        for name in ["base:cable", "base:cable_t0", "base:cable_t1", "cable_t7"] {
            assert!(is_cable_name(name), "{name}");
        }
        for name in ["base:cable_support", "base:cable_junction", "base:pipe_t1"] {
            assert!(!is_cable_name(name), "{name}");
        }
        for name in ["base:generator", "base:generator_t2", "generator_t3"] {
            assert!(is_generator_name(name), "{name}");
        }
        for name in [
            "base:gas_generator_t1",
            "base:steam_engine_t0",
            "base:generator_core",
        ] {
            assert!(!is_generator_name(name), "{name}");
        }
    }
}
