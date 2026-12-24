//! 生物的造型：一种一张部件表，关节按动作转。
//!
//! 只有纯数据和纯函数。玩法层按种类名取 [`Species`]，按 [`Species::tile_names`] 找好
//! 六张贴图的驻留槽，拼成 [`CreatureSkin`]；画法与玩家形象共用同一种盒子。

mod models;
pub mod pack;
mod pack_parse;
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

/// 有专门造型的种类。野生动物不在这里逐个列名：它们的部件和贴图名全在材质包里。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Species {
    Hound,
    Dairy,
    /// 带鞍的乳畜，坐骑。
    Mount,
    Fowl,
    Fleece,
    Shocker,
    Blinker,
    /// 材质包里的野生动物，值是它在 [`CreatureBook`] 里的序号。
    Wild(u16),
}

impl Species {
    /// 内置造型的种类。
    pub const ALL: [Self; 7] = [
        Self::Hound,
        Self::Dairy,
        Self::Mount,
        Self::Fowl,
        Self::Fleece,
        Self::Shocker,
        Self::Blinker,
    ];

    /// 内置种类在 [`Self::ALL`] 中的固定下标；野生动物返回 `None`。
    pub(super) fn index(self) -> Option<usize> {
        Self::ALL.iter().position(|&s| s == self)
    }

    /// 内置种类在 `models/creatures.json` 中的键名；野生动物的键在 [`CreatureBook`] 里，这里为空串。
    pub const fn key(self) -> &'static str {
        match self {
            Self::Hound => "hound",
            Self::Dairy => "dairy",
            Self::Mount => "mount",
            Self::Fowl => "fowl",
            Self::Fleece => "fleece",
            Self::Shocker => "shocker",
            Self::Blinker => "blinker",
            Self::Wild(_) => "",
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
            "base:mob_shocker" => Some(Self::Shocker),
            "base:mob_blinker" => Some(Self::Blinker),
            _ => None,
        }
    }

    /// 内置种类六张贴图在内容包里的键；野生动物的见 [`CreatureModel::tiles`]。
    pub fn tile_names(self) -> [String; 6] {
        let set = match self {
            Self::Hound => "hound",
            Self::Dairy | Self::Mount => "dairy",
            Self::Fowl => "fowl",
            Self::Fleece => "fleece",
            Self::Shocker => "shocker",
            Self::Blinker => "blinker",
            Self::Wild(_) => "",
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
        let anim = &ActorAnim {
            leg: anim.leg * model.swing,
            ..*anim
        };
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
