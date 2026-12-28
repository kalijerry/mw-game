//! 器具造型数据：`models/<名字>.json` 里的盒子、骨骼和定位点。
//!
//! 长度单位 1/16 格，角度是度，三个角按 Z·Y·X 相乘，和建模软件一致。
//! 这些文件和 `.bbmodel` 互转（`tools/held_model.py`），格式约定见 `art/README.md`。

use super::{GearKind, GEAR_IMAGES};
use glam::{EulerRot, Mat4, Quat, Vec3};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use std::sync::LazyLock;

const UNIT: f32 = 1. / 16.;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Model {
    bones: Vec<Bone>,
    pub(super) boxes: Vec<BoxPart>,
    points: Vec<Point>,
}

/// 一节可动或摆了角度的组。`draw` 是拉满时比静止多转的角度，中间按进度线性插值。
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Bone {
    #[serde(rename = "name")]
    _name: String,
    pivot: [f32; 3],
    #[serde(default)]
    turn: [f32; 3],
    #[serde(default)]
    draw: [f32; 3],
    /// 父节在前面，序号一定更小。
    #[serde(default)]
    parent: Option<usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct BoxPart {
    at: [f32; 3],
    size: [f32; 3],
    #[serde(default)]
    turn: [f32; 3],
    #[serde(default)]
    bone: Option<usize>,
    /// 六个面的贴图，[`GEAR_IMAGES`] 的序号，按 `NORMALS` 顺序。
    #[serde(rename = "tex", deserialize_with = "images")]
    pub(super) images: [u16; 6],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    name: String,
    at: [f32; 3],
    #[serde(default)]
    bone: Option<usize>,
}

fn images<'de, D: Deserializer<'de>>(from: D) -> Result<[u16; 6], D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Tex {
        All(String),
        Each([String; 6]),
    }
    let names = match Tex::deserialize(from)? {
        Tex::All(name) => std::array::from_fn(|_| name.clone()),
        Tex::Each(names) => names,
    };
    let mut out = [0; 6];
    for (slot, name) in out.iter_mut().zip(names) {
        let found = GEAR_IMAGES.iter().position(|i| *i == name);
        *slot = found.ok_or_else(|| D::Error::custom(format!("未知贴图 {name}")))? as u16;
    }
    Ok(out)
}

fn rotation(deg: Vec3) -> Mat4 {
    let [x, y, z] = deg.to_array().map(f32::to_radians);
    Mat4::from_quat(Quat::from_euler(EulerRot::ZYX, z, y, x))
}

/// 某一拉弓进度下摆好的造型。
pub(super) struct Posed<'a> {
    model: &'a Model,
    bones: Vec<Mat4>,
}

impl Model {
    pub(super) fn pose(&self, draw: f32) -> Posed<'_> {
        let mut bones: Vec<Mat4> = Vec::with_capacity(self.bones.len());
        for bone in &self.bones {
            let pivot = Vec3::from(bone.pivot) * UNIT;
            let turn = Vec3::from(bone.turn) + Vec3::from(bone.draw) * draw;
            let own =
                Mat4::from_translation(pivot) * rotation(turn) * Mat4::from_translation(-pivot);
            bones.push(match bone.parent {
                Some(parent) => bones[parent] * own,
                None => own,
            });
        }
        Posed { model: self, bones }
    }
}

impl Posed<'_> {
    fn under(&self, bone: Option<usize>) -> Mat4 {
        bone.map_or(Mat4::IDENTITY, |i| self.bones[i])
    }

    /// 每个盒子：摆放矩阵、尺寸（格）和贴图。
    pub(super) fn boxes(&self) -> impl Iterator<Item = (Mat4, [f32; 3], [u16; 6])> + '_ {
        self.model.boxes.iter().map(|b| {
            let at = Mat4::from_translation(Vec3::from(b.at) * UNIT);
            let place = self.under(b.bone) * at * rotation(Vec3::from(b.turn));
            (place, b.size.map(|v| v * UNIT), b.images)
        })
    }

    /// 名叫 `name` 的定位点。
    pub(super) fn points<'a>(&'a self, name: &'a str) -> impl Iterator<Item = Vec3> + 'a {
        let named = self.model.points.iter().filter(move |p| p.name == name);
        named.map(|p| self.under(p.bone).transform_point3(Vec3::from(p.at) * UNIT))
    }
}

macro_rules! models {
    ($($name:ident: $file:literal),*) => {
        $(static $name: LazyLock<Model> = LazyLock::new(|| {
            // 造型随程序编译，单元测试逐个读过。
            serde_json::from_str(include_str!(concat!("models/", $file, ".json")))
                .expect(concat!("models/", $file, ".json 格式不对"))
        });)*
    };
}

models!(BOW: "bow", CROSSBOW: "crossbow", ARROW: "arrow", SWORD: "sword", PICKAXE: "pickaxe",
    AXE: "axe", SHOVEL: "shovel", HOE: "hoe", HAMMER: "hammer", SPEAR: "spear");

pub(super) fn of(kind: GearKind) -> &'static Model {
    match kind {
        GearKind::Bow => &BOW,
        GearKind::Crossbow => &CROSSBOW,
        GearKind::Arrow => &ARROW,
        GearKind::Sword => &SWORD,
        GearKind::Pickaxe => &PICKAXE,
        GearKind::Axe => &AXE,
        GearKind::Shovel => &SHOVEL,
        GearKind::Hoe => &HOE,
        GearKind::Hammer => &HAMMER,
        GearKind::Spear => &SPEAR,
    }
}
