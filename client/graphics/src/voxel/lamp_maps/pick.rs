//! 哪几盏灯占着灯影图：取离相机最近的，灯和周围区块都没变就不重画。
use super::super::chunk_table::ChunkTable;
use super::super::select;
use super::casters::Casters;
use super::LAMPS;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_scene::voxel::lamps::Lamp;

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
    /// 画图时周围区块的样子；还没画过时为 `None`。
    pub drawn: Option<u64>,
    /// 与这盏灯的重画标记一起更新，六面共用。
    pub(super) casters: Casters,
}

/// 各套图现在归谁。
#[derive(Default)]
pub struct Roster {
    pub held: [Option<Held>; LAMPS],
    /// 范围里最近的一批灯，近的在前，第一项是离相机多远。
    near: Vec<(f32, Lamp)>,
    /// 表不变时，有灯的槽位也不变；只重算这些灯离镜头多远。
    slots: Vec<u32>,
    version: Option<u64>,
    eye: Option<Vec3>,
}

impl Roster {
    /// 原地转头时排名不变，延到本帧的灯影仍要接着画。
    fn rank_nearby(&mut self, table: &ChunkTable, eye: Vec3) {
        if self.version != Some(table.version()) {
            self.version = Some(table.version());
            self.slots.clear();
            self.slots.extend(
                (0..table.len() as u32).filter(|&slot| !table.chunk(slot).lamps.is_empty()),
            );
        } else if self.eye == Some(eye) {
            return;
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
    }

    /// 让离 `eye` 最近的灯占着图，返回这一帧要重画的位置，近的在前。
    pub fn choose(&mut self, table: &ChunkTable, eye: Vec3) -> Vec<(usize, u64)> {
        self.rank_nearby(table, eye);
        let cut = self.near.get(LAMPS).map_or(REACH, |(away, _)| *away);
        let near = &self.near[..self.near.len().min(LAMPS)];
        for held in &mut self.held {
            if held
                .as_ref()
                .is_some_and(|h| !near.iter().any(|(_, lamp)| *lamp == h.lamp))
            {
                *held = None;
            }
        }
        let mut stale = Vec::new();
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
                drawn: None,
                casters: Casters::default(),
            });
            held.fade = ((cut - away) / FADE).clamp(0., 1.);
            let now = held.casters.update(table, &lamp);
            if held.drawn != Some(now) {
                stale.push((slot, now));
            }
        }
        // 刚进世界时一张都没有，一次画齐。
        if self.held.iter().flatten().any(|h| h.drawn.is_some()) {
            stale.truncate(PER_FRAME);
        }
        stale
    }

    pub fn entries(&self) -> [Entry; LAMPS] {
        self.held.each_ref().map(|held| match held {
            Some(h) if h.drawn.is_some() => entry(&h.lamp, h.fade),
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
                .find(|h| h.lamp == *lamp && h.drawn.is_some())
                .map_or(0., |h| h.fade);
            let part = (1. - mapped).min(((cut - away) / FADE).clamp(0., 1.));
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
mod tests {
    use super::*;

    #[test]
    fn lamps_facing_away_wait_behind_the_others() {
        let lamp = |side| Lamp {
            panel: [0; 2],
            at: [0.; 3],
            color: [255; 3],
            level: 14,
            side,
        };
        let eye = Vec3::new(0., 3., 0.);
        assert_eq!(rank(&lamp([0; 3]), eye), 3.);
        assert_eq!(rank(&lamp([0, 1, 0]), eye), 3.);
        assert_eq!(rank(&lamp([0, -1, 0]), eye), 3. + BEHIND);
    }

    #[test]
    fn a_fading_map_and_the_list_add_up_to_one_lamp() {
        let lamp = |x: f32| Lamp {
            panel: [0; 2],
            at: [x, 0., 0.],
            color: [255; 3],
            level: 14,
            side: [0; 3],
        };
        let mut roster = Roster {
            near: vec![(3., lamp(3.)), (20., lamp(20.)), (45., lamp(45.))],
            ..Default::default()
        };
        roster.held[2] = Some(Held {
            lamp: lamp(3.),
            fade: 0.25,
            drawn: Some(1),
            casters: Casters::default(),
        });
        let mut list = [Entry::zeroed(); 8];
        roster.rest(&mut list);
        let parts = list.map(|e| e.color[3]);
        assert_eq!(parts[..4], [0.75, 1., 0.5, 0.]);
        assert_eq!(roster.entries()[2].color[3] + parts[0], 1.);
        // 图还没画好的灯全由清单算。
        roster.held[2].as_mut().unwrap().drawn = None;
        roster.rest(&mut list);
        assert_eq!(list[0].color[3], 1.);
    }

    #[test]
    fn coloured_lamps_are_as_bright_as_fire() {
        let lamp = |color| Lamp {
            panel: [0; 2],
            at: [0.; 3],
            color,
            level: 14,
            side: [0; 3],
        };
        let luma = |c: Vec3| c.dot(Vec3::new(0.2126, 0.7152, 0.0722));
        let (fire, green) = (tint(&lamp([255; 3])), tint(&lamp([40, 255, 60])));
        assert!(fire.x > 2.5 * fire.z);
        assert!(green.y > 4. * green.x);
        assert!((luma(fire) - luma(green)).abs() < 0.01);
    }
}
