//! 世界里会动的光源：掉落的发光物、别人手里的、箭和身上的火。
//! 只改画面。挑灯不碰显卡，近的优先，挤在一起的同色灯并成一盏。

use glam::{DVec3, Vec3};
use mw_graphics::caps::MOVING_LIGHT_LIMIT as LIMIT;
use mw_graphics::voxel::lighting::LocalLight;
use mw_play::VoxelGame;
use mw_scene::voxel::actors::ActorRenderInstance;
use mw_scene::voxel::drops::DropPose;
use mw_scene::voxel::figure::Person;
use mw_world::{BlockId, BlockRegistry, WHITE};
use std::collections::BTreeMap;

/// 离相机超过这么远不收。
const REACH: f64 = 56.;
/// 这么近的同色灯并成一盏。
const MERGE: f64 = 1.;
/// 箭头上的余火很弱，只够看清落点。
const ARROW_LEVEL: u8 = 4;
const ARROW_KIND: &str = "base:shot_arrow";
/// 身上着火和火把差不多亮，偏暗一点。
const BURN_LEVEL: u8 = 12;
const BURN_SWAY: f64 = 0.08;
/// 别人胸口和自己身体中部相对脚底的高度。
const CHEST: f32 = 1.2;
const WAIST: f32 = 0.9;
/// 掉落物的光心比底面高这么多，免得贴着地面算遮挡。
const DROP_RISE: f64 = 0.5;

/// 光的来源。编号里带上它，不同来源的同号对象不会撞。
#[derive(Clone, Copy)]
pub(crate) enum Kind {
    Drop = 1,
    PeerMain,
    PeerOff,
    Arrow,
    Burning,
    OwnMain,
    OwnOff,
}

/// 稳定编号。高位避开移动空间和电路灯用的小号。
pub(crate) fn source_id(kind: Kind, raw: u64) -> u64 {
    (1 << 62) | ((kind as u64) << 56) | (raw & ((1 << 56) - 1))
}

/// 方块发的光：强度和颜色；不发光是 `None`。
pub(crate) fn block_glow(game: &VoxelGame, block: BlockId) -> Option<(u8, [u8; 3])> {
    let level = game.registry().emission(block);
    (level > 0).then(|| (level, game.registry().emission_color(block)))
}

struct Source {
    id: u64,
    at: DVec3,
    color: [u8; 3],
    level: u8,
    /// 亮度倍数，火光摇曳用。
    sway: f32,
    /// 到相机距离的平方。
    far: f64,
}

/// 每帧重填，缓冲留着复用。
#[derive(Default)]
pub(super) struct Glows {
    eye: DVec3,
    found: Vec<Source>,
    lights: Vec<LocalLight>,
    pub(super) flame_strength: Option<f32>,
}

impl Glows {
    pub(super) fn begin(&mut self, eye: DVec3) {
        self.eye = eye;
        self.found.clear();
    }

    fn offer(&mut self, id: u64, at: DVec3, level: u8, color: [u8; 3], sway: f32) {
        let far = at.distance_squared(self.eye);
        if far <= REACH * REACH {
            self.found.push(Source {
                id,
                at,
                color,
                level,
                sway,
                far,
            });
        }
    }

    /// `glow` 按物品编号给出发光方块的强度和颜色。
    pub(super) fn drops(
        &mut self,
        poses: &[DropPose],
        glow: impl Fn(u32) -> Option<(u8, [u8; 3])>,
    ) {
        for pose in poses {
            if let Some((level, color)) = glow(pose.item_id) {
                let mut at = DVec3::from(pose.pos);
                at.y += f64::from(pose.lift) + DROP_RISE;
                self.offer(source_id(Kind::Drop, pose.id), at, level, color, 1.);
            }
        }
    }

    /// 别人两只手里的方块。自己（编号 0）由手那边负责。
    pub(super) fn people(
        &mut self,
        people: &[Person],
        holding: &BTreeMap<u64, String>,
        off_holding: &BTreeMap<u64, String>,
        glow: impl Fn(&str) -> Option<(u8, [u8; 3])>,
    ) {
        for person in people.iter().filter(|p| p.id != 0) {
            let at = person.feet + (person.turn * Vec3::Y * CHEST).as_dvec3();
            for (kind, keys) in [(Kind::PeerMain, holding), (Kind::PeerOff, off_holding)] {
                if let Some((level, color)) = keys.get(&person.id).and_then(|k| glow(k)) {
                    self.offer(source_id(kind, person.id), at, level, color, 1.);
                }
            }
        }
    }

    /// 飞着和插着的箭。
    pub(super) fn arrows(&mut self, actors: &[ActorRenderInstance]) {
        for arrow in actors.iter().filter(|a| a.kind_name == ARROW_KIND) {
            let mut at = DVec3::from(arrow.pos);
            at.y += f64::from(arrow.height) * 0.5;
            let id = source_id(Kind::Arrow, arrow.id);
            self.offer(id, at, ARROW_LEVEL, WHITE, 1.);
        }
    }

    /// 本机玩家身上的火。`ms` 是游戏时间。
    pub(super) fn burning(&mut self, feet: DVec3, up: Vec3, ms: u64) {
        let at = feet + (up * WAIST).as_dvec3();
        let t = ms as f64 / 1000.;
        // 两个不成整数比的快慢叠在一起，看不出循环。
        let wave = 0.6 * (t * 9.1).sin() + 0.4 * (t * 23.7).sin();
        let gain = self.flame_strength.map_or(1., f64::from);
        let sway = (1. + BURN_SWAY * wave * gain) as f32;
        let id = source_id(Kind::Burning, 0);
        self.offer(id, at, BURN_LEVEL, WHITE, sway);
    }

    /// 近的优先收下，结果与来源交来的顺序无关。
    pub(super) fn pick(&mut self) -> &[LocalLight] {
        self.found.sort_unstable_by(|a, b| {
            let near = a.far.total_cmp(&b.far);
            near.then(b.level.cmp(&a.level)).then(a.id.cmp(&b.id))
        });
        self.lights.clear();
        let mut kept = [0; LIMIT];
        for (i, s) in self.found.iter().enumerate() {
            let n = self.lights.len();
            if n == LIMIT {
                break;
            }
            let covered = kept[..n].iter().any(|&k| {
                let other: &Source = &self.found[k];
                other.color == s.color
                    && other.level >= s.level
                    && other.at.distance_squared(s.at) <= MERGE * MERGE
            });
            if !covered {
                kept[n] = i;
                let mut light = LocalLight::glow(s.id, s.at, s.color, s.level);
                light.intensity *= s.sway;
                self.lights.push(light);
            }
        }
        &self.lights
    }
}

#[cfg(test)]
mod tests;
