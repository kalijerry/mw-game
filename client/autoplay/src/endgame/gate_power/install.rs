//! 用玩家操作摆放跃迁门供电线路，并核对实际接入。

use super::{cable_tier, neighbors, Direction, GateSupply, Part, Route};
use crate::bot::{Bot, Stuck};
use crate::endgame::{TOOLS, WARP_GATE_CORE, WARP_POWER_TIER};
use crate::power::FLAT;
use crate::rigs::strip_ns;
use mw_world::block::AIR;
use mw_world::body::cells_of;
use mw_world::BlockPos;
use std::collections::BTreeSet;

fn gate_directions() -> impl Iterator<Item = (Direction, Direction)> {
    FLAT.into_iter()
        .flat_map(|dir @ [x, _, z]| [[z, 0, -x], [-z, 0, x]].map(move |side| (dir, side)))
}

impl Bot {
    // 只读接入电缆的额定档位，带载由门的权威状态确认。
    fn gate_cable_tier(&self, gate: BlockPos) -> Result<Option<u8>, Stuck> {
        if strip_ns(self.name(gate)) != WARP_GATE_CORE {
            return Err(format!("跃迁门核心 {gate:?} 已不在原位"));
        }
        if neighbors(gate).any(|p| self.game.block(p).is_none()) {
            return Err("跃迁门周围尚未载入，无法确定已有接线".into());
        }
        let mut cables = neighbors(gate).filter_map(|p| cable_tier(self.name(p)));
        match (cables.next(), cables.next()) {
            (None, _) => Ok(None),
            (Some(tier @ WARP_POWER_TIER..=7), None) => Ok(Some(tier)),
            _ => Err("跃迁门紧邻的电缆档位不足或有多条接入，无法确定供电线路".into()),
        }
    }

    pub(in crate::endgame) fn wire_gate(
        &mut self,
        gate: BlockPos,
        depth: u32,
    ) -> Result<GateSupply, Stuck> {
        let existing = self.gate_cable_tier(gate)?;
        let route = gate_directions()
            .filter_map(|(dir, side)| Route::build(self, gate, dir, side, false))
            .filter(|route| {
                (existing.is_none()
                    || (existing == Some(WARP_POWER_TIER)
                        && self.check_gate_part(&route.line[0]).is_ok()))
                    && route.fits(self, gate)
            })
            .max_by_key(|route| {
                let installed = |part: &&Part| self.check_gate_part(part).is_ok();
                let sources = route.source_parts().filter(installed).count();
                (sources, route.placement_order().filter(installed).count())
            });
        let Some(route) = route else {
            if let Some(tier) = existing {
                if tier == WARP_POWER_TIER && self.has_legacy_gate_feed(gate) {
                    return Err(concat!(
                        "跃迁门旧线只接了一台二档发电机，额定每秒 90 单位，",
                        "单扇区吊装需要 500，还差 410。线路还受二档电缆（240）",
                        "和三档变压器（270）限制"
                    )
                    .into());
                }
                // 玩家电网可以是别的拓扑，接着由门页和点火回执验证，不改接它。
                return Ok(GateSupply::Existing(tier));
            }
            return Err(format!(
                "跃迁门 {gate:?} 周围没有避开工装与现有接线的五档线路，未能补齐单扇区吊装所需的每秒 500 单位"
            ));
        };

        // 已有工装在施工寻路时也视为不可挖。
        let tools = TOOLS
            .into_iter()
            .flat_map(|(item, offsets)| offsets.map(move |off| (item, gate.offset(off))));
        let cells: Vec<_> = tools
            .filter(|&(item, at)| strip_ns(self.name(at)) == item)
            .filter_map(|(_, at)| self.game.block(at).map(|block| (at, block)))
            .flat_map(|(at, block)| {
                std::iter::once(at).chain(cells_of(self.game.registry(), at, block))
            })
            .collect();
        let installed = route
            .placement_order()
            .filter(|part| self.check_gate_part(part).is_ok())
            .flat_map(|part| part.cells.iter().copied())
            .collect::<Vec<_>>();
        let protected: Vec<_> = cells
            .into_iter()
            .chain(installed)
            .map(|p| [p.x, p.y, p.z])
            .filter(|&key| self.mine.insert(key))
            .collect();
        let mut kept = Vec::new();
        let result = (|| {
            for part in route.placement_order() {
                if self.check_gate_part(part).is_ok() {
                    continue;
                }
                self.obtain(part.item, 1, depth + 1)?;
                self.keep(part.item, 1);
                kept.push(part.item);
            }
            self.face(gate)?;
            if self.gate_cable_tier(gate)? != existing || !route.fits(self, gate) {
                return Err("备料后跃迁门接线位置已变化".into());
            }
            for part in route.placement_order() {
                if self.check_gate_part(part).is_ok() {
                    continue;
                }
                if part.cells.iter().any(|&p| self.game.block(p) != Some(AIR)) {
                    return Err(format!("跃迁门接线位置 {:?} 已被占用", part.at));
                }
                // 贴门引线留到最后，接通前重新核对工地附近有没有额外搭线。
                if part.at == route.line[0].at {
                    for already_placed in route.placement_order().filter(|p| p.at != part.at) {
                        self.check_gate_part(already_placed)?;
                    }
                    if self.gate_cable_tier(gate)?.is_some() || !route.connected(self) {
                        return Err("跃迁门的升压线路发生了额外接触".into());
                    }
                }
                self.place_link(part.item, part.at, route.dir)
                    .map_err(|why| {
                        format!("跃迁门接线在 {:?} 摆 {} 时中断：{why}", part.at, part.item)
                    })?;
                self.check_gate_part(part)?;
                // 保护整机的所有占格，避免下一次走位时挖掉整机。
                self.mine.extend(part.cells.iter().map(|p| [p.x, p.y, p.z]));
            }
            for part in route.placement_order() {
                self.check_gate_part(part)?;
            }
            if !route.connected(self) {
                return Err("跃迁门的升压线路发生了额外接触".into());
            }
            if self.gate_cable_tier(gate)? != Some(WARP_POWER_TIER) {
                return Err("跃迁门没有实际接入五档电缆".into());
            }
            let sources = route.sources.as_ref().ok_or("跃迁门专用线路缺少两路电源")?;
            Ok(GateSupply::Dedicated(
                sources.each_ref().map(|part| part.at),
            ))
        })();
        for item in kept {
            self.release(item, 1);
        }
        for key in protected {
            self.mine.remove(&key);
        }
        if result.is_ok() {
            for part in route.placement_order() {
                self.mine.extend(part.cells.iter().map(|p| [p.x, p.y, p.z]));
            }
        }
        result
    }

    fn has_legacy_gate_feed(&self, gate: BlockPos) -> bool {
        gate_directions()
            .filter_map(|(dir, side)| Route::build(self, gate, dir, side, true))
            .any(|route| {
                route.connected(self)
                    && route
                        .placement_order()
                        .all(|part| self.check_gate_part(part).is_ok())
            })
    }

    pub(super) fn check_gate_part(&self, part: &Part) -> Result<(), Stuck> {
        let actual: BTreeSet<_> = self
            .game
            .block(part.at)
            .into_iter()
            .flat_map(|block| cells_of(self.game.registry(), part.at, block))
            .chain([part.at])
            .filter(|&p| self.game.machine_home(p) == part.at)
            .collect();
        if strip_ns(self.name(part.at)) != part.item
            || actual.len() != part.cells.len()
            || part.cells.iter().any(|p| !actual.contains(p))
        {
            return Err(format!(
                "跃迁门接线设备 {} 在 {:?} 的实际占格不符",
                part.item, part.at
            ));
        }
        Ok(())
    }
}
