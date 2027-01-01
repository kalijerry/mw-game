//! 生物的造型：一种一张部件表，关节按动作转。
//!
//! 只有纯数据和纯函数。玩法层按种类名取 [`Species`]，按 [`Species::tile_names`] 找好
//! 六张贴图的驻留槽，拼成 [`CreatureSkin`]；画法与玩家形象共用同一种盒子。

mod beasts;
mod caravan;
pub mod herd;
mod models;
pub mod pack;
mod pack_parse;
mod people;
mod pose;
mod shape;
mod strike;

pub use pack::{CreatureBook, CreatureModel, CreaturePart};
pub use pose::{Bone, BoneSpec, BONES};
pub use shape::{CreatureShape, ShapeJoint, JOINT_BYTES};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Species {
    Hound,
    Dairy,
    /// 带鞍的乳畜，坐骑。
    Mount,
    Fowl,
    Fleece,
    Shocker,
    Blinker,
    Crawler,
    Glider,
    Wanderer,
    Archer,
    Trader,
    PackBeast,
    /// 材质包里的野生动物，值是它在 [`CreatureBook`] 里的序号。
    Wild(u16),
}

impl Species {
    /// 内置造型的种类。
    pub const ALL: [Self; 13] = [
        Self::Hound,
        Self::Dairy,
        Self::Mount,
        Self::Fowl,
        Self::Fleece,
        Self::Shocker,
        Self::Blinker,
        Self::Crawler,
        Self::Glider,
        Self::Wanderer,
        Self::Archer,
        Self::Trader,
        Self::PackBeast,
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
            Self::Crawler => "crawler",
            Self::Glider => "glider",
            Self::Wanderer => "wanderer",
            Self::Archer => "archer",
            Self::Trader => "wandering_trader",
            Self::PackBeast => "pack_beast",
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
            "base:mob_crawler" => Some(Self::Crawler),
            "base:mob_glider" => Some(Self::Glider),
            "base:mob_blinker" => Some(Self::Blinker),
            "base:mob_wanderer" => Some(Self::Wanderer),
            "base:mob_wanderer_ranged" => Some(Self::Archer),
            "base:wandering_trader" => Some(Self::Trader),
            "base:pack_beast" => Some(Self::PackBeast),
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
            Self::Crawler => "crawler",
            Self::Glider => "glider",
            Self::Wanderer => "wanderer",
            Self::Archer => "archer",
            Self::Trader => "wandering_trader",
            Self::PackBeast => "pack_beast",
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

/// 一个部件：挂在哪根骨头上，自己的转轴点（没有时用骨头的），中心和半边长，长什么样。
struct Piece {
    bone: Bone,
    pivot: Option<[f32; 3]>,
    centre: Vec3,
    half: Vec3,
    look: Skin,
}

impl CreatureSkin {
    /// 逐个给出部件：材质包有这一种就用包里的，没有用内置的。
    fn each_piece(&self, mut give: impl FnMut(Piece)) {
        let mut piece = |bone, pivot, lo, hi, look| {
            let (lo, hi) = (Vec3::from(lo) * UNIT, Vec3::from(hi) * UNIT);
            let (centre, half) = ((lo + hi) / 2., (hi - lo) / 2.);
            give(Piece {
                bone,
                pivot,
                centre,
                half,
                look,
            });
        };
        if let Some(model) = &self.model {
            for part in &model.parts {
                let look = Skin {
                    tiles: part.faces.map(|slot| self.tiles[slot as usize]),
                    glow: part.glow,
                    uv: part.uv,
                };
                piece(part.bone, part.pivot, part.lo, part.hi, look);
            }
            return;
        }
        for part in models::parts(self.species) {
            let look = Skin {
                tiles: [self.tiles[part.colour as usize]; 6],
                glow: part.glow,
                uv: None,
            };
            piece(part.bone, None, part.lo, part.hi, look);
        }
    }

    /// 骨骼表。
    fn bones(&self) -> [BoneSpec; BONES] {
        let own = self.model.as_ref().map(|m| m.bones);
        own.unwrap_or_else(|| pose::builtin_bones(self.species))
    }

    /// 趴下时身子下降多少，1/40 格。
    fn lie_drop(&self) -> f32 {
        let own = self.model.as_ref().map(|m| m.lie_drop);
        own.unwrap_or_else(|| pose::builtin_lie(self.species))
    }

    /// 这一种实际摆的幅度：长腿的摆得小。
    fn paced(&self, anim: &ActorAnim) -> ActorAnim {
        ActorAnim {
            leg: anim.leg * self.model.as_ref().map_or(1., |m| m.swing),
            ..*anim
        }
    }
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
    let order = skin
        .model
        .as_ref()
        .map_or(&pose::DEFAULT_ORDER, |m| &m.order);
    let pose = pose::skeleton_with(
        skin.species,
        &skin.bones(),
        order,
        skin.lie_drop(),
        &skin.paced(anim),
        skin.down,
    );
    skin.each_piece(|part| {
        let idx = part.bone as usize;
        let turned = match part.pivot {
            Some(pivot) => pose.parent[idx] * pose::about(pivot, pose.rot[idx]),
            None => pose.world[idx],
        };
        let at = root * turned * Affine3A::from_translation(part.centre);
        push_box(out, at, part.half, &part.look, light);
    });
}

#[cfg(test)]
mod herd_tests;
#[cfg(test)]
mod pack_tests;
#[cfg(test)]
mod tests;
