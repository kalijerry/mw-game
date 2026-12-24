//! 生物的造型：一种一张部件表，关节按动作转。
//!
//! 只有纯数据和纯函数。玩法层按种类名取 [`Species`]，按 [`Species::tile_names`] 找好
//! 六张贴图的驻留槽，拼成 [`CreatureSkin`]；画法与玩家形象共用同一种盒子。

mod models;
mod models_wild;
pub mod pack;
mod pose;

pub use pack::{CreatureBook, CreatureModel, CreaturePart};
pub use pose::{Bone, BoneSpec, BONES};

use crate::voxel::actor_anim::ActorAnim;
use crate::voxel::figure::{push_box, Skin};
use crate::voxel::mesh::MeshPart;
use glam::{Affine3A, Quat, Vec3};
use std::f32::consts::PI;
use std::sync::Arc;

/// 模型单位换成格。
const UNIT: f32 = 1. / 40.;

/// 一种生物每套贴图的名字后缀，下标即部件表里的颜色位。
pub const TILE_SLOTS: [&str; 6] = ["coat", "under", "trim", "dark", "accent", "eye"];

/// 有专门造型的种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Hound,
    Dairy,
    /// 带鞍的乳畜，坐骑。
    Mount,
    Fowl,
    Fleece,
    SnowElk,
    Hare,
    Boar,
    Cavy,
    Shocker,
    Blinker,
}

impl Species {
    pub const ALL: [Self; 11] = [
        Self::Hound,
        Self::Dairy,
        Self::Mount,
        Self::Fowl,
        Self::Fleece,
        Self::SnowElk,
        Self::Hare,
        Self::Boar,
        Self::Cavy,
        Self::Shocker,
        Self::Blinker,
    ];

    /// 种类在 [`Self::ALL`] 中的固定下标。
    pub(super) const fn index(self) -> usize {
        self as usize
    }

    /// 在 `models/creatures.json` 中的键名。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Hound => "hound",
            Self::Dairy => "dairy",
            Self::Mount => "mount",
            Self::Fowl => "fowl",
            Self::Fleece => "fleece",
            Self::SnowElk => "snow_elk",
            Self::Hare => "hare",
            Self::Boar => "boar",
            Self::Cavy => "marsh_cavy",
            Self::Shocker => "shocker",
            Self::Blinker => "blinker",
        }
    }

    /// 种类名对应的造型；没有专门造型的返回空。
    pub fn of(kind: &str) -> Option<Self> {
        match kind {
            "base:fauna_work_hound" => Some(Self::Hound),
            "base:animal_dairy" => Some(Self::Dairy),
            "base:mount" => Some(Self::Mount),
            "base:animal_fowl" => Some(Self::Fowl),
            "base:animal_fleece" => Some(Self::Fleece),
            "base:fauna_snow_elk" => Some(Self::SnowElk),
            "base:fauna_hare" => Some(Self::Hare),
            "base:fauna_boar" => Some(Self::Boar),
            "base:fauna_marsh_cavy" => Some(Self::Cavy),
            "base:mob_shocker" => Some(Self::Shocker),
            "base:mob_blinker" => Some(Self::Blinker),
            _ => None,
        }
    }

    /// 六张贴图在内容包里的键。
    pub fn tile_names(self) -> [String; 6] {
        let set = match self {
            Self::Hound => "hound",
            Self::Dairy | Self::Mount => "dairy",
            Self::Fowl => "fowl",
            Self::Fleece => "fleece",
            Self::SnowElk => "snow_elk",
            Self::Hare => "hare",
            Self::Boar => "boar",
            Self::Cavy => "marsh_cavy",
            Self::Shocker => "shocker",
            Self::Blinker => "blinker",
        };
        TILE_SLOTS.map(|slot| format!("base:creature_{set}_{slot}"))
    }
}

/// 画一只生物要的东西。
#[derive(Clone, Debug, PartialEq)]
pub struct CreatureSkin {
    pub species: Species,
    /// 按 [`TILE_SLOTS`] 顺序的驻留贴图槽。
    pub tiles: [u16; 6],
    /// 倒下了：趴在地上不动。
    pub down: bool,
    /// 来自材质包的部件表覆写；为 `None` 时使用内置表。
    pub model: Option<Arc<CreatureModel>>,
}

/// 在 `feet`（区块内坐标）上画一只。模型正面朝 -Z，`yaw` 为 0 时面向 +Z。
pub(crate) fn push_creature(
    out: &mut MeshPart,
    feet: [f32; 3],
    yaw: f32,
    anim: &ActorAnim,
    skin: &CreatureSkin,
    light: [u8; 2],
) {
    let yaw = anim.yaw.unwrap_or(yaw);
    let root = Affine3A::from_rotation_translation(Quat::from_rotation_y(yaw + PI), feet.into());
    if let Some(model) = skin.model.as_deref() {
        let pose = pose::skeleton_with(
            skin.species,
            &model.bones,
            &model.order,
            model.lie_drop,
            anim,
            skin.down,
        );
        for part in &model.parts {
            let (lo, hi) = (Vec3::from(part.lo) * UNIT, Vec3::from(part.hi) * UNIT);
            let look = Skin {
                tiles: part.faces.map(|slot| skin.tiles[slot as usize]),
                glow: part.glow,
                uv: part.uv,
            };
            let idx = part.bone as usize;
            let bone_tf = match part.pivot {
                Some(pivot) => pose.parent[idx] * pose::about(pivot, pose.rot[idx]),
                None => pose.world[idx],
            };
            let at = root * bone_tf * Affine3A::from_translation((lo + hi) / 2.);
            push_box(out, at, (hi - lo) / 2., &look, light);
        }
        return;
    }
    let bones = pose::builtin_bones(skin.species);
    let lie = pose::builtin_lie(skin.species);
    let pose = pose::skeleton_with(
        skin.species,
        &bones,
        &pose::DEFAULT_ORDER,
        lie,
        anim,
        skin.down,
    );
    for part in models::parts(skin.species) {
        let (lo, hi) = (Vec3::from(part.lo) * UNIT, Vec3::from(part.hi) * UNIT);
        let look = Skin {
            tiles: [skin.tiles[part.colour as usize]; 6],
            glow: part.glow,
            uv: None,
        };
        let at = root * pose.world[part.bone as usize] * Affine3A::from_translation((lo + hi) / 2.);
        push_box(out, at, (hi - lo) / 2., &look, light);
    }
}

#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod tests;
