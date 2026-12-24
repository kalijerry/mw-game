//! 存档：姿态、速度、朝向、操作杆、进水与时间戳写进空间的附加数据，方块由空间表自己存。
//!
//! 兼容旧版 `FORMAT = 1`（无时间戳、维度与操作杆，按缺省迁移），新写入使用 `FORMAT = 2`。
//! 严禁把物理库内部句柄、渲染句柄或进程指针写入存档。
mod hydro;
mod state;
use crate::catalog::Catalog;
use crate::fleet::{Fleet, State, RATE};
use crate::heading::Heading;
use crate::launch::bounds;
pub use hydro::{extract_hydro, HydroNote};
use mw_motion::{Pose, Quat};
use mw_save::{Reader, Writer};
use mw_space_store::{SpaceKey, Spaces};
use mw_vehicle::{Controls, Memory, Wheel};
use state::{read_finite_f32, read_flag};
mod decode_note_ops;
pub use decode_note_ops::decode_note;

/// 附加数据开头的标记，用来认出哪些空间是载具。
const MARK: &str = "vehicle";
/// 旧版载具附加数据格式（只读迁移）。
const FORMAT_V1: u8 = 1;
/// 当前载具附加数据格式。
pub const NOTE_VERSION: u8 = 2;
/// 写在扩展区开头的无核心下落体标记；普通载具和旧档都不带它。
const LOOSE_TAG: &[u8] = b"mw:loose\0";

/// 解码后的载具附加数据记录。
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleNote {
    /// 原始格式版本（旧档迁移后仍保留来源版本供审计）。
    pub version: u8,
    /// 车头朝向。
    pub heading: Heading,
    /// 空间姿态（位置、朝向、线速度、角速度）。
    pub pose: Pose,
    /// 进水与控制状态记忆。
    pub memory: Memory,
    /// 保存时刻的游戏时间（整数毫秒；旧档为 `None`）。
    pub time_ms: Option<u64>,
    /// 所属维度稳定标识（空字符串或旧档为 `None`）。
    pub dim: Option<String>,
    /// 原样保留的未知扩展字节。
    pub extensions: Vec<u8>,
}

impl VehicleNote {
    /// 解析扩展区中的 `mw:hydro\0` 水动力快照；旧版 V1/V2 存档返回 `Ok(None)`。
    pub fn hydro(&self) -> Result<Option<HydroNote>, String> {
        extract_hydro(&self.extensions)
    }
}

impl Fleet {
    /// 存档前调用：把每辆的状态写进自己的空间（附带当前时间与维度）。
    pub fn write_notes(&self, spaces: &mut Spaces) {
        let time_ms = self.done.unwrap_or(0) * 1000 / RATE;
        self.write_notes_at(spaces, time_ms, "");
    }

    /// 按显式游戏时刻与维度标识写入各载具的附加数据。
    pub fn write_notes_at(&self, spaces: &mut Spaces, time_ms: u64, dim: &str) {
        for (key, b) in &self.berths {
            let memory = match &b.state {
                State::Live(id) => self.physics.memory(*id).unwrap_or_default(),
                State::Frozen(_, m) => m.clone(),
                // 镜像归服务端存。
                State::Mirrored(..) => continue,
            };
            let mut existing_ext = spaces
                .get(*key)
                .and_then(|s| decode_note(s.note()).ok().flatten())
                .map(|n| n.extensions)
                .unwrap_or_default();
            if let State::Live(id) = b.state {
                if let Some(st) = self.physics.status(id) {
                    let v = self.physics.hold_flood_volumes(id);
                    hydro::embed_from_live(&mut existing_ext, &st, v);
                }
            }
            state::embed_state(&mut existing_ext, &memory);
            crate::armor_save::embed_from_fleet(self, *key, &mut existing_ext);
            if b.loose && !existing_ext.starts_with(LOOSE_TAG) {
                existing_ext.splice(0..0, LOOSE_TAG.iter().copied());
            } else if !b.loose && existing_ext.starts_with(LOOSE_TAG) {
                existing_ext.drain(..LOOSE_TAG.len());
            }
            let pose = self.pose_of(b);
            let mut w = Writer::new();
            w.str(MARK).u8(NOTE_VERSION).u8(b.heading.code());
            for v in pose.at.iter().chain(&pose.turn.0) {
                w.u64(v.to_bits());
            }
            for v in pose.velocity.iter().chain(&pose.spin) {
                w.u64(v.to_bits());
            }
            w.u64(time_ms).str(dim);
            let c = memory.controls;
            w.u32(c.throttle.to_bits())
                .u32(c.steer.to_bits())
                .u32(c.lift.to_bits())
                .u8(u8::from(c.brake))
                .u8(u8::from(c.manned));
            w.u32(memory.flood.len() as u32);
            for v in memory.flood {
                w.u32(v.to_bits());
            }
            w.u32(memory.wheels.len() as u32);
            for wh in &memory.wheels {
                for axis in wh.cell {
                    w.i32(axis);
                }
                w.u32(wh.droop.to_bits())
                    .u32(wh.steer.to_bits())
                    .u32(wh.roll.to_bits())
                    .u8(u8::from(wh.ground))
                    .u32(wh.slip.to_bits());
            }
            w.bytes(&existing_ext);
            if let Some(s) = spaces.get_mut(*key) {
                s.set_note(w.finish());
            }
        }
    }

    /// 读档后调用：认领空间表里的载具。它们先冻结着，周围加载齐了自己醒来。
    /// 返回读不懂的空间编号，那些原样留着不动。
    pub fn restore(&mut self, spaces: &Spaces, catalog: &Catalog) -> Vec<SpaceKey> {
        self.restore_in(spaces, catalog, "")
    }

    /// 同 [`Self::restore`]，若 `expected_dim` 非空且存档记录了维度，则拒绝跨维度同号附着。
    pub fn restore_in(
        &mut self,
        spaces: &Spaces,
        catalog: &Catalog,
        expected_dim: &str,
    ) -> Vec<SpaceKey> {
        let mut bad = Vec::new();
        for (key, space) in spaces.iter() {
            if space.wrap().is_some() {
                continue;
            }
            let decoded = match decode_note(space.note()) {
                Ok(Some(note)) => note,
                Ok(None) => continue,
                Err(_) => {
                    bad.push(key);
                    continue;
                }
            };
            if !expected_dim.is_empty() {
                if let Some(saved_dim) = &decoded.dim {
                    if saved_dim != expected_dim {
                        bad.push(key);
                        continue;
                    }
                }
            }
            let core = space
                .cells()
                .into_iter()
                .find_map(|(p, b)| catalog.is_core(b).then_some(p));
            if let Some(ms) = decoded.time_ms {
                let ticks = ms.saturating_mul(RATE) / 1000;
                self.done = Some(self.done.map_or(ticks, |d| d.min(ticks)));
            }
            let loose = decoded.extensions.starts_with(LOOSE_TAG);
            self.restore_armor(key, &decoded.extensions);
            self.thaw_later(
                key,
                decoded.heading,
                core,
                loose,
                bounds(space),
                (decoded.pose, decoded.memory),
            );
        }
        bad
    }
}
