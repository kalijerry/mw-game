//! 自动化铁轨与功能矿车运行推进（在 `step_adrift` 末尾、`step_circuit` 之前调用）：
//! - 探测铁轨：有矿车压过时向普通信号件输出满强度 15，向相邻比较器输出容器满度（0..=15）；
//! - 激活铁轨：通电弹下普通矿车乘客、锁定漏斗矿车、引燃炸药矿车；断电解锁漏斗矿车；
//! - 炸药矿车：撞击/高坠或引信归零时复用 `mw-mod-blast` 统一爆炸通道起爆并清除实体。

use super::{
    cart_comparator_level, MAX_SIGNAL_LEVEL, TNT_CART_FALL_SPEED, TNT_CART_FUSE_MS,
    TNT_CART_IMPACT_SPEED,
};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::Result;
use mw_circuit::Piece;
use mw_coord::Coord;
use mw_sandbox::rail::{ACTIVATOR_BLOCK, DETECTOR_BLOCK};
use mw_transport::{is_rideable_cart, CartImpact, CART_HOPPER_KIND, CART_TNT_KIND};
use mw_world::sim_range::SimRange;
use mw_world::{BlockAccess, BlockPos};
use std::collections::BTreeMap;

/// 端口面序与 `mw_circuit::site_port` 一致：+x, -x, +y, -y, +z, -z。
const PORT_FACES: [[Coord; 3]; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 1, 0],
    [0, -1, 0],
    [0, 0, 1],
    [0, 0, -1],
];

const HORIZ_AND_BELOW: [[Coord; 3]; 5] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, -1, 0]];

/// 单格铁轨周围是否存在电路元件或有效信号输出（用于判断加速轨与道岔是否受信号控制）。
pub(in crate::authority::wildlife) fn has_signal_control(
    st: &AuthorityState,
    cell: [Coord; 3],
) -> (bool, bool) {
    let Some((_, terrain)) = st.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return (false, false);
    };
    let land = crate::authority::decks::Land(terrain);
    let names = &st.catalog.block_names;
    let mut wired = false;
    let mut powered = st.dim.circuit.level(cell) > 0;
    if powered {
        wired = true;
    }
    for d in HORIZ_AND_BELOW {
        let (Some(x), Some(y), Some(z)) = (
            cell[0].checked_add(d[0]),
            cell[1].checked_add(d[1]),
            cell[2].checked_add(d[2]),
        ) else {
            continue;
        };
        let p = [x, y, z];
        if st.dim.circuit.level(p) > 0 {
            wired = true;
            powered = true;
        }
        if let Some(id) = land.block(BlockPos::new(p[0], p[1], p[2])) {
            if let Some(name) = names.get(id.0 as usize) {
                if name == DETECTOR_BLOCK || Piece::parse(name).is_some() {
                    wired = true;
                }
            }
        }
    }
    (wired, powered)
}

impl AuthorityState {
    /// 推进本维度全部自动化铁轨、漏斗矿车吸物/卸货、动力炉推动与炸药矿车引信。
    pub(in crate::authority::wildlife) fn step_rail_automation(
        &mut self,
        impacts: &[(u64, CartImpact)],
        sim: Option<&SimRange>,
    ) -> Result<()> {
        let now_ms = self.dim.world.now_ms();
        let dt_ms = u64::from(self.dim.world.tick_ms());
        let live_carts = self.dim.wildlife.all_live_cart_ids();
        self.dim.wildlife.carts.retain_ids(&live_carts);
        let carts = self.dim.wildlife.all_carts_in_sim(sim);
        let items = self.dim.chests.items().clone();

        let mut detector_hits: BTreeMap<[Coord; 3], u8> = BTreeMap::new();
        let mut eject_riders: Vec<u64> = Vec::new();
        let mut explode_ids: Vec<(u64, [Coord; 3])> = Vec::new();
        let impact_map: BTreeMap<u64, CartImpact> = impacts.iter().copied().collect();

        for &(id, ref kind, pos_mm) in &carts {
            let cell = pos_mm.map(|v| v.div_euclid(1_000));
            let block = self
                .dim
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .and_then(|(_, t)| {
                    let bid = crate::authority::decks::Land(t)
                        .block(BlockPos::new(cell[0], cell[1], cell[2]))?;
                    self.catalog
                        .block_names
                        .get(bid.0 as usize)
                        .map(String::as_str)
                });
            let (_, powered) = has_signal_control(self, cell);
            match block {
                Some(DETECTOR_BLOCK) => {
                    let comp = self
                        .dim
                        .wildlife
                        .carts
                        .get(id)
                        .and_then(|r| r.container.as_ref())
                        .map_or(0, cart_comparator_level);
                    let entry = detector_hits.entry(cell).or_insert(0);
                    *entry = (*entry).max(comp);
                }
                Some(ACTIVATOR_BLOCK) => {
                    if powered {
                        if is_rideable_cart(kind) {
                            eject_riders.extend(self.dim.wildlife.riders_of(id));
                        } else if kind == CART_HOPPER_KIND {
                            if let Some(rec) = self.dim.wildlife.carts.ensure(id, kind, &items) {
                                rec.locked = true;
                            }
                        } else if kind == CART_TNT_KIND {
                            if let Some(rec) = self.dim.wildlife.carts.ensure(id, kind, &items) {
                                rec.fuse_ms.get_or_insert(TNT_CART_FUSE_MS);
                            }
                        }
                    } else if kind == CART_HOPPER_KIND {
                        if let Some(rec) = self.dim.wildlife.carts.ensure(id, kind, &items) {
                            rec.locked = false;
                        }
                    }
                }
                _ => {}
            }

            if kind == CART_TNT_KIND {
                let hit = impact_map.get(&id).copied().unwrap_or_default();
                let crash = hit.fell_speed >= TNT_CART_FALL_SPEED
                    || hit.wall_speed >= TNT_CART_IMPACT_SPEED;
                let mut fuse_done = false;
                if let Some(rec) = self.dim.wildlife.carts.records.get_mut(&id) {
                    if let Some(left) = rec.fuse_ms.as_mut() {
                        *left = left.saturating_sub(dt_ms);
                        if *left == 0 {
                            fuse_done = true;
                        }
                    }
                }
                if crash || fuse_done {
                    explode_ids.push((id, cell));
                }
            }
        }

        for player in eject_riders {
            self.dim.wildlife.set_rider(player, None);
        }

        self.sync_detector_ports(&detector_hits, now_ms);
        self.push_coupled_carts(&carts);

        for (id, cell) in explode_ids {
            let exploded = self.detonate_cart_blast(cell)?;
            if exploded {
                self.dim.wildlife.carts.remove(id);
                self.dim.wildlife.despawn(id);
            } else if let Some(rec) = self.dim.wildlife.carts.records.get_mut(&id) {
                rec.fuse_ms = None;
            }
        }

        self.step_hopper_cart_pickup(now_ms, sim)?;
        self.step_cart_unload(now_ms, sim)?;
        Ok(())
    }

    fn sync_detector_ports(&mut self, hits: &BTreeMap<[Coord; 3], u8>, now_ms: u64) {
        if hits.is_empty() && self.dim.wildlife.carts.active_detectors.is_empty() {
            return;
        }
        let _ = self.observe_circuit();
        let prev = std::mem::take(&mut self.dim.wildlife.carts.active_detectors);
        let neighbors = self.dim.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID);
        let is_cmp = |pos: [Coord; 3]| -> bool {
            let Some((_, terrain)) = neighbors else {
                return false;
            };
            let land = crate::authority::decks::Land(terrain);
            land.block(BlockPos::new(pos[0], pos[1], pos[2]))
                .and_then(|id| self.catalog.block_names.get(id.0 as usize))
                .is_some_and(|n| n.starts_with("base:signal_compare"))
        };
        let face_levels: Vec<([Coord; 3], [u8; 6])> = hits
            .iter()
            .map(|(&cell, &comp)| {
                let levels: [u8; 6] = std::array::from_fn(|f| {
                    let d = PORT_FACES[f];
                    let (Some(x), Some(y), Some(z)) = (
                        cell[0].checked_add(d[0]),
                        cell[1].checked_add(d[1]),
                        cell[2].checked_add(d[2]),
                    ) else {
                        return MAX_SIGNAL_LEVEL;
                    };
                    if is_cmp([x, y, z]) {
                        comp
                    } else {
                        MAX_SIGNAL_LEVEL
                    }
                });
                (cell, levels)
            })
            .collect();
        let site = self.dim.circuit.site_mut();
        for cell in prev {
            if !hits.contains_key(&cell) {
                site.emit(cell, None, now_ms);
            }
        }
        for (cell, levels) in face_levels {
            site.set_port(cell, 0x3f, 0);
            for (face, level) in levels.into_iter().enumerate() {
                site.drive_port(cell, face as u8, level, now_ms);
            }
            self.dim.wildlife.carts.active_detectors.insert(cell);
        }
    }
}
