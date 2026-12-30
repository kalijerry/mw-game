//! 哪几盏灯占着灯影图：取离相机最近的，灯和周围区块都没变就不重画。
use super::super::chunk_table::ChunkTable;
use super::super::select;
use super::casters::{Casters, ALL_FACES};
use super::LAMPS;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use mw_scene::voxel::lamps::Lamp;

mod experiment;

/// 这么多格以外的灯不投影子。
const REACH: f32 = 48.;
/// 离名额边缘不到这么多格的灯逐渐淡掉，进出名额时看不出跳变。
const FADE: f32 = 6.;
/// 背对着相机的灯当作远这么多格。
const BEHIND: f32 = 12.;
/// 一帧最多重画几盏，其余下一帧再画。
const PER_FRAME: usize = 2;
/// 没有指定颜色的灯：近处偏黄的火光，与着色器的 `lamp_light` 相同。
const FIRE: Vec3 = Vec3::new(0.72, 0.38, 0.155);
/// 按余弦受光后平均变暗，补回来。
const FACING_GAIN: f32 = 1.4;

/// 着色器读的一盏灯。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct Entry {
    pub at: [f32; 4],
    pub color: [f32; 4],
    pub side: [f32; 4],
}

/// 占着一套图的灯。
pub struct Held {
    pub lamp: Lamp,
    fade: f32,
    /// 六个图层是否都已初始化。
    pub drawn: bool,
    /// 六面共用的投影区块与未提交的改动。
    pub(super) casters: Casters,
}

impl Held {
    /// 只在这一盏灯的所有待画面都录入命令后提交。
    pub fn recorded(&mut self) {
        self.drawn = true;
        self.casters.dirty = 0;
    }
}

/// 各套图现在归谁。
#[derive(Default)]
pub struct Roster {
    pub held: [Option<Held>; LAMPS],
    /// 范围里最近的一批灯，近的在前，第一项是离相机多远。
    near: Vec<(f32, Lamp)>,
    /// 表不变时，有灯的槽位也不变；只重算这些灯离镜头多远。
    slots: Vec<u32>,
    order: Vec<usize>,
    version: Option<u64>,
    eye: Option<Vec3>,
    reservoir: Option<Box<experiment::State>>,
}

impl Roster {
    /// 原地转头时排名不变，延到本帧的灯影仍要接着画。
    fn rank_nearby(&mut self, table: &ChunkTable, eye: Vec3) -> bool {
        if self.version != Some(table.version()) {
            self.version = Some(table.version());
            self.slots.clear();
            self.slots.extend(
                (0..table.len() as u32).filter(|&slot| !table.chunk(slot).lamps.is_empty()),
            );
        } else if self.eye == Some(eye) {
            return false;
        }
        self.eye = Some(eye);
        self.near.clear();
        self.near.extend(
            self.slots
                .iter()
                .copied()
                .filter(|&slot| select::distance_sq(table, slot, eye) < (REACH + 14.).powi(2))
                .flat_map(|slot| {
                    let origin = table.origins()[slot as usize];
                    table.chunk(slot).lamps.iter().map(move |lamp| Lamp {
                        at: [
                            origin[0] + lamp.at[0],
                            origin[1] + lamp.at[1],
                            origin[2] + lamp.at[2],
                        ],
                        ..*lamp
                    })
                })
                .map(|lamp| (rank(&lamp, eye), lamp))
                .filter(|(away, _)| *away < REACH),
        );
        self.near.sort_by(|a, b| {
            let place = |l: &Lamp| l.at.map(f32::to_bits);
            (a.0.total_cmp(&b.0)).then_with(|| place(&a.1).cmp(&place(&b.1)))
        });
        true
    }

    fn keep_slots(&mut self, table: &ChunkTable, projections: &[Mat4; 6]) {
        let near = &self.near[..self.near.len().min(LAMPS)];
        for slot in 0..LAMPS {
            let Some(old) = self.held[slot].as_ref().map(|h| h.lamp) else {
                continue;
            };
            if near.iter().any(|(_, lamp)| *lamp == old) {
                continue;
            }
            // 优先保留仍在排名里的原灯。同位置和半径的灯只在彼此交接时复用图层。
            let replacement = near.iter().map(|&(_, lamp)| lamp).find(|lamp| {
                lamp.at == old.at
                    && lamp.level == old.level
                    && self.held.iter().flatten().all(|h| h.lamp != *lamp)
            });
            if let Some(lamp) = replacement {
                let held = self.held[slot].as_mut().unwrap();
                held.casters.update(table, &lamp, projections);
                // 新灯先走清单，直到有符合当前投影体的图。
                held.drawn &= held.casters.dirty == 0;
                held.lamp = lamp;
            } else {
                self.held[slot] = None;
            }
        }
    }

    fn assign_slots(&mut self) {
        let cut = self.near.get(LAMPS).map_or(REACH, |(away, _)| *away);
        let near = &self.near[..self.near.len().min(LAMPS)];
        self.order.clear();
        for &(away, lamp) in near {
            let same = |h: &Option<Held>| h.as_ref().is_some_and(|h| h.lamp == lamp);
            let Some(slot) = (self.held.iter().position(same))
                .or_else(|| self.held.iter().position(Option::is_none))
            else {
                continue;
            };
            let held = self.held[slot].get_or_insert_with(|| Held {
                lamp,
                fade: 0.,
                drawn: false,
                casters: Casters::default(),
            });
            held.fade = ((cut - away) / FADE).clamp(0., 1.);
            if !self.order.contains(&slot) {
                self.order.push(slot);
            }
        }
    }

    /// 让离 `eye` 最近的灯占着图，返回本帧重画的槽和面掩码，近的在前。
    #[cfg(test)]
    pub fn choose(
        &mut self,
        table: &ChunkTable,
        eye: Vec3,
        projections: &[Mat4; 6],
    ) -> Vec<(usize, u8)> {
        self.choose_with_view(table, eye, projections, None)
    }

    pub(super) fn choose_with_view(
        &mut self,
        table: &ChunkTable,
        eye: Vec3,
        projections: &[Mat4; 6],
        view: Option<Mat4>,
    ) -> Vec<(usize, u8)> {
        mw_trace::zone!("draw.scene.lamps.choose");
        let changed = self.rank_nearby(table, eye);
        if let Some(view) = view {
            self.select_maps(table, eye, view, projections, changed);
        } else if changed {
            self.keep_slots(table, projections);
            self.assign_slots();
        }
        let mut stale = Vec::new();
        for &slot in &self.order {
            let held = self.held[slot].as_mut().unwrap();
            held.casters.update(table, &held.lamp, projections);
            let mask = if held.drawn {
                held.casters.dirty
            } else {
                ALL_FACES
            };
            if mask != 0 {
                stale.push((slot, mask));
            }
        }
        // 刚进世界时一张都没有，一次画齐。
        let budget = if self.held.iter().flatten().any(|h| h.drawn) {
            PER_FRAME
        } else {
            LAMPS
        };
        if mw_trace::recording() {
            let count_faces = |jobs: &[(usize, u8)]| -> u32 {
                jobs.iter().map(|(_, mask)| mask.count_ones()).sum()
            };
            let split = stale.len().min(budget);
            let (due, deferred) = stale.split_at(split);
            let all = self.held.iter().flatten().count() as u32 * ALL_FACES.count_ones();
            let redrawn = count_faces(due);
            let pending = count_faces(deferred);
            static HIT: mw_trace::Site =
                mw_trace::Site::new("lamp shadow faces reused", file!(), line!());
            static DRAW: mw_trace::Site =
                mw_trace::Site::new("lamp shadow faces redrawn", file!(), line!());
            static WAIT: mw_trace::Site =
                mw_trace::Site::new("lamp shadow faces deferred", file!(), line!());
            mw_trace::plot(&HIT, f64::from(all - redrawn - pending));
            mw_trace::plot(&DRAW, f64::from(redrawn));
            mw_trace::plot(&WAIT, f64::from(pending));
        }
        stale.truncate(budget);
        stale
    }

    pub fn entries(&self) -> [Entry; LAMPS] {
        self.held.each_ref().map(|held| match held {
            Some(h) if h.drawn => entry(&h.lamp, h.fade),
            _ => Entry::zeroed(),
        })
    }

    /// 把没有图、或图正在淡入淡出的灯写进 `into`，其余项不动。
    /// 两边的几成加起来正好是一盏，灯进出名额时总亮度不变。
    pub fn rest(&self, into: &mut [Entry]) {
        // 装不下时，快到末尾的也逐渐淡掉。
        let cut = (self.near.get(into.len())).map_or(REACH, |(away, _)| *away);
        let mut count = 0;
        for (away, lamp) in &self.near {
            if *away >= cut || count == into.len() {
                break;
            }
            let mapped = (self.held.iter().flatten())
                .find(|h| h.lamp == *lamp && h.drawn)
                .map_or(0., |h| h.fade);
            let total = ((cut - away) / FADE).clamp(0., 1.);
            let part = if self.reservoir.is_some() {
                (total - mapped).max(0.)
            } else {
                (1. - mapped).min(total)
            };
            if part > 0. {
                into[count] = entry(lamp, part);
                count += 1;
            }
        }
    }
}

/// `part` 是这盏灯算几成。
fn entry(lamp: &Lamp, part: f32) -> Entry {
    Entry {
        at: Vec3::from(lamp.at).extend(f32::from(lamp.level)).into(),
        color: tint(lamp).extend(part).into(),
        side: Vec3::from(lamp.side.map(f32::from))
            .extend(f32::from(u16::from_le_bytes(lamp.panel)))
            .into(),
    }
}

/// 灯离相机多远。嵌在地里、墙里又背对着相机的灯，照亮的地方多半看不见，排到后面。
fn rank(lamp: &Lamp, eye: Vec3) -> f32 {
    let to = eye - Vec3::from(lamp.at);
    let away = to.dot(Vec3::from(lamp.side.map(f32::from))) < 0.;
    to.length() + if away { BEHIND } else { 0. }
}

/// 灯的线性颜色。指定了颜色的灯和火光一样亮，只是颜色不同。
pub(in crate::voxel) fn tint(lamp: &Lamp) -> Vec3 {
    let luma = Vec3::new(0.2126, 0.7152, 0.0722);
    let strength = f32::from(lamp.level) / 14.;
    let color = if lamp.color == [255; 3] {
        FIRE
    } else {
        let c = Vec3::from(lamp.color.map(|v| (f32::from(v) / 255.).powf(2.2)));
        c * (FIRE.dot(luma) / c.dot(luma).max(0.05))
    };
    color * strength * strength * FACING_GAIN
}

#[cfg(test)]
mod tests;
