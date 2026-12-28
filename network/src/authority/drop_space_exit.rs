//! 载具与附着空间掉落物脱离及消失迁出：与单机共用 `mw_drops` 边界判定和速度换算，经交接日志提交。

use super::handoff_hook::Part;
use super::state::AuthorityState;
use super::writers;
use anyhow::Result;
use mw_mod_drops::{
    outside_vehicle_bounds, release_to_outer_vel, DropLocation, DropsSnapshot, DEFAULT_FRAME,
    DROPS_ID,
};
use mw_motion::Pose;
use mw_runtime::RawCmd;
use mw_space::Placed;
use mw_space_store::SpaceKey;
use mw_world::{from_i64, Coord};
use std::collections::BTreeSet;

/// 将附着空间局部位置与速度连续换算到外层世界（经 `release_to_outer_vel` 只叠加一次表面速度）。
pub(in crate::authority) fn release_drop_to_outer(
    pos: [f64; 3],
    vel: [f32; 3],
    pose: Pose,
) -> ([f64; 3], [f32; 3]) {
    let outer_pos = pose.point_out(pos);
    let vel_local_in_outer = pose.way_out(vel.map(f64::from));
    let surface_vel = pose.surface_velocity(outer_pos);
    let outer_vel = release_to_outer_vel(vel_local_in_outer, surface_vel);
    (outer_pos, outer_vel.map(|v| v as f32))
}

fn round_mm(v: [f64; 3]) -> Option<[Coord; 3]> {
    let [x, y, z] = v.map(|c| from_i64((c * 1000.0).round() as i64));
    v.iter().all(|c| c.is_finite()).then_some([x?, y?, z?])
}

fn encode_move_loc(id: u64, pos: [f64; 3], vel: [f32; 3], dim: &str) -> Option<String> {
    let p = round_mm(pos)?;
    let v = round_mm(vel.map(f64::from))?;
    Some(format!(
        "move_loc {id} {} {} {} {} {} {} {dim} 0 {DEFAULT_FRAME}",
        p[0], p[1], p[2], v[0], v[1], v[2]
    ))
}

impl AuthorityState {
    /// 记录当前维度下含有掉落物的附着空间姿态（没有空间掉落时零分配返回）。
    pub(in crate::authority) fn space_drop_poses(&self) -> Vec<(SpaceKey, Pose)> {
        let Some((_, snap)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return Vec::new();
        };
        if snap.locs.is_empty() {
            return Vec::new();
        }
        let dim = self.route.cur_dim.as_str();
        let keys: BTreeSet<SpaceKey> = snap
            .locs
            .values()
            .filter_map(|loc| {
                (loc.dim == dim)
                    .then_some(loc.space)
                    .flatten()
                    .map(SpaceKey)
            })
            .collect();
        let now_ms = self.world.now_ms();
        keys.into_iter()
            .filter_map(|key| Some((key, self.decks.at(key.0, now_ms)?.placed.pose)))
            .collect()
    }

    /// 构造将已消失空间名下全部掉落物迁回外层世界的多行 `move_loc` 载荷。
    pub(in crate::authority) fn evacuate_spaces_payload(
        &self,
        gone: &[(SpaceKey, Option<Pose>)],
    ) -> Option<Vec<u8>> {
        if gone.is_empty() {
            return None;
        }
        let (_, snap) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID)?;
        if snap.locs.is_empty() {
            return None;
        }
        let dim = self.route.cur_dim.as_str();
        let mut lines = Vec::new();
        for d in &snap.drops {
            let loc = snap.location_of(d.id);
            let Some(space_id) = (loc.dim == dim).then_some(loc.space).flatten() else {
                continue;
            };
            let Some((_, pose)) = gone.iter().find(|(k, _)| k.0 == space_id) else {
                continue;
            };
            let (pos, vel) = match pose {
                Some(p) => release_drop_to_outer(d.pos, d.vel, *p),
                None => (d.pos, d.vel),
            };
            if let Some(line) = encode_move_loc(d.id, pos, vel, dim) {
                lines.push(line);
            }
        }
        (!lines.is_empty()).then(|| lines.join("\n").into_bytes())
    }

    /// 构造从 `pre_poses` 中筛出已不存在空间后的迁出载荷。
    pub(in crate::authority) fn missing_space_drops_payload(
        &self,
        pre_poses: &[(SpaceKey, Pose)],
    ) -> Option<Vec<u8>> {
        let gone: Vec<_> = pre_poses
            .iter()
            .filter(|(k, _)| !self.decks.has_space(*k))
            .map(|(k, p)| (*k, Some(*p)))
            .collect();
        self.evacuate_spaces_payload(&gone)
    }

    /// 环 `key` 马上要收走：散落在上面的东西放到外面同一处，直直往下掉。
    ///
    /// 环面是弯的，要用带弯曲的 `placed` 换算，只用姿态会差出几千格。环是凭空收走的，
    /// 不留环边一百多格每秒的速度，免得东西飞远找不着。
    pub(in crate::authority) fn drop_off_ring(
        &mut self,
        key: SpaceKey,
        placed: Option<&Placed>,
    ) -> Result<()> {
        let (Some(placed), Some((_, snap))) =
            (placed, self.world.snapshot_of::<DropsSnapshot>(DROPS_ID))
        else {
            return Ok(());
        };
        let dim = self.route.cur_dim.as_str();
        let here = DropLocation::in_space(dim, key.0);
        let aboard = snap.drops.iter();
        let aboard = aboard.filter(|d| snap.location_of(d.id).same_space(&here));
        let lines: Vec<_> = aboard
            .filter_map(|d| encode_move_loc(d.id, placed.point_out(d.pos), [0.0; 3], dim))
            .collect();
        if !lines.is_empty() {
            self.land_drops_host(writers::FLEET, lines.join("\n").into_bytes())?;
        }
        Ok(())
    }

    /// 构造指定消失空间列表的迁出载荷（优先用消失前保存的姿态）。
    pub(in crate::authority) fn gone_space_drops_payload(
        &self,
        gone: &[SpaceKey],
        pre_poses: &[(SpaceKey, Pose)],
    ) -> Option<Vec<u8>> {
        if gone.is_empty() {
            return None;
        }
        let list: Vec<_> = gone
            .iter()
            .map(|&key| {
                let pose = pre_poses
                    .iter()
                    .find_map(|(k, p)| (*k == key).then_some(*p));
                (key, pose)
            })
            .collect();
        self.evacuate_spaces_payload(&list)
    }

    /// 构造掉落域交接日志 `Part`，返回 `(writer, op, rev, part)`。
    pub(in crate::authority) fn drops_evacuate_part(
        &self,
        writer: u64,
        op_override: Option<u64>,
        payload: &[u8],
    ) -> (u64, u64, u64, Part) {
        let rev = self.world.revision(DROPS_ID).unwrap_or(0);
        let op = op_override.unwrap_or(rev + 1);
        let part = self.world_part(DROPS_ID, (writer, op), payload);
        (writer, op, rev, part)
    }

    /// 在 `commit_decks` 之后提交同一条日志里附带的掉落迁出载荷。
    pub(in crate::authority) fn submit_drops_part(
        &mut self,
        meta: (u64, u64, u64),
        payload: Vec<u8>,
    ) -> Result<()> {
        let (player, op, expected_revision) = meta;
        self.world
            .submit(RawCmd {
                target: DROPS_ID.into(),
                player,
                op,
                expected_revision,
                payload,
            })
            .map_err(|e| anyhow::anyhow!("drops evacuate submit failed: {e:?}"))?;
        Ok(())
    }

    /// 步进后扫描当前维度附着空间掉落物：离开载具包围盒或所属空间已消失的统一经日志迁回外层。
    pub(in crate::authority) fn evacuate_departed_drops(&mut self) -> Result<()> {
        let Some((_, snap)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            return Ok(());
        };
        if snap.locs.is_empty() {
            return Ok(());
        }
        let dim = self.route.cur_dim.as_str();
        let mut lines = Vec::new();
        for d in &snap.drops {
            let loc = snap.location_of(d.id);
            let Some(space_id) = (loc.dim == dim).then_some(loc.space).flatten() else {
                continue;
            };
            let key = SpaceKey(space_id);
            let expected = DropLocation::in_space(dim, space_id);
            if !loc.same_space(&expected) {
                continue;
            }
            if !self.decks.has_space(key) {
                if let Some(line) = encode_move_loc(d.id, d.pos, d.vel, dim) {
                    lines.push(line);
                }
                continue;
            }
            if self.decks.ring_def(space_id).is_some() {
                continue;
            }
            let Some((pose, bounds)) = self
                .decks
                .yard
                .as_ref()
                .and_then(|y| Some((y.fleet.pose(key)?, y.fleet.bounds(key)?)))
            else {
                continue;
            };
            if outside_vehicle_bounds(d.pos, bounds) {
                let (pos, vel) = release_drop_to_outer(d.pos, d.vel, pose);
                if let Some(line) = encode_move_loc(d.id, pos, vel, dim) {
                    lines.push(line);
                }
            }
        }
        if !lines.is_empty() {
            self.land_drops_host(writers::FLEET, lines.join("\n").into_bytes())?;
        }
        Ok(())
    }
}
