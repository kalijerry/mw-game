//! 有立体结构的手持器具：弓、弩、箭、剑和长柄工具。
//!
//! 手坐标系同 [`super`]：原点在握点，+Y 向上，+Z 朝前，单位为格。
//! 面上的 `image` 按 [`GEAR_IMAGES`] 的顺序取贴图，材质档只换 [`Metal`] 对应的那一张。
//! 动画只需要给拉弓进度：弓臂怎么弯、弦和箭退到哪里由模型自己算，
//! [`Gear::nock`] 告诉姿态那一侧拉弦的手该放在哪。
mod ranged;
mod tools;

use super::{push_box, Quad};
use glam::{Mat4, Vec3};

/// 部件用到的贴图，顺序就是 `image` 编号。第四张（`head`）按材质档换。
pub const GEAR_IMAGES: [&str; 5] = ["wood", "wrap", "cord", "head", "feather"];
const WOOD: u16 = 0;
const WRAP: u16 = 1;
const CORD: u16 = 2;
const HEAD: u16 = 3;
const FEATHER: u16 = 4;

/// 器具的形状。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GearKind {
    /// 弓。
    Bow,
    /// 弩。
    Crossbow,
    /// 单支箭。
    Arrow,
    /// 剑。
    Sword,
    /// 镐。
    Pickaxe,
    /// 斧。
    Axe,
    /// 铲。
    Shovel,
    /// 锄。
    Hoe,
    /// 锤。
    Hammer,
    /// 矛。
    Spear,
}

impl GearKind {
    /// 模型是否随拉弓进度变化。
    pub fn draws(self) -> bool {
        matches!(self, Self::Bow | Self::Crossbow)
    }
}

/// 刃口和箭头的材质。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Metal {
    /// 木。
    Wood,
    /// 石。
    Stone,
    /// 燧石。
    Flint,
    /// 铜。
    Copper,
    /// 青铜。
    Bronze,
    /// 铁。
    Iron,
    /// 钢。
    Steel,
}

impl Metal {
    /// 贴图名里的后缀。
    pub fn name(self) -> &'static str {
        match self {
            Self::Wood => "wood",
            Self::Stone => "stone",
            Self::Flint => "flint",
            Self::Copper => "copper",
            Self::Bronze => "bronze",
            Self::Iron => "iron",
            Self::Steel => "steel",
        }
    }
}

/// 物品键（带不带 `base:` 都行）对应的器具；别的物品返回 `None`。
pub fn gear_of(key: &str) -> Option<(GearKind, Metal)> {
    let key = key.strip_prefix("base:").unwrap_or(key);
    match key {
        "bow" => return Some((GearKind::Bow, Metal::Flint)),
        "crossbow" => return Some((GearKind::Crossbow, Metal::Iron)),
        _ => {}
    }
    // 模具和样板只是印着工具形状的块，不算工具。
    if key.starts_with("mold_") || key.starts_with("pattern_") {
        return None;
    }
    let (material, shape) = key.rsplit_once('_')?;
    if material == "arrow" {
        let metal = match shape {
            "flint" => Metal::Flint,
            "bronze" => Metal::Bronze,
            "steel" => Metal::Steel,
            _ => return None,
        };
        return Some((GearKind::Arrow, metal));
    }
    let kind = match shape {
        "sword" => GearKind::Sword,
        "pick" | "pickaxe" => GearKind::Pickaxe,
        "axe" => GearKind::Axe,
        "shovel" => GearKind::Shovel,
        "hoe" => GearKind::Hoe,
        "hammer" => GearKind::Hammer,
        "spear" => GearKind::Spear,
        _ => return None,
    };
    let metal = match material {
        "wooden" => Metal::Wood,
        "stone" => Metal::Stone,
        "copper" => Metal::Copper,
        "bronze" => Metal::Bronze,
        "iron" | "tool" => Metal::Iron,
        "steel" => Metal::Steel,
        _ => return None,
    };
    Some((kind, metal))
}

/// 一件器具此刻的网格和两个挂点。
#[derive(Clone, Debug)]
pub struct Gear {
    /// 手坐标系里的面。
    pub quads: Vec<Quad>,
    /// 弓弩弦上搭箭的点：拉弦的手放这里。
    pub nock: Option<[f32; 3]>,
    /// 双手持握时第二只手扶的地方；弓的另一只手在 [`Gear::nock`]，这里为空。
    pub off_hand: Option<[f32; 3]>,
    /// 弓弩上箭头尖的位置；没搭箭时没有。弩只在上好弦（进度 1）时有。
    pub muzzle: Option<[f32; 3]>,
}

/// 只认形状，给姿态用：物品键（带不带 `base:` 都行）是哪一类器具。
pub fn kind_of(key: &str) -> Option<GearKind> {
    gear_of(key).map(|(kind, _)| kind)
}

/// `draw` 是拉弓或上弦的进度，0 到 1；不是弓弩时忽略。
pub fn gear(kind: GearKind, draw: f32) -> Gear {
    let draw = if draw.is_finite() {
        draw.clamp(0., 1.)
    } else {
        0.
    };
    match kind {
        GearKind::Bow => ranged::bow(draw),
        GearKind::Crossbow => ranged::crossbow(draw),
        GearKind::Arrow => ranged::loose_arrow(),
        _ => tools::tool(kind),
    }
}

/// 贴图上一格见方的长度：16 像素铺半格，和图标薄片一样大。
const TILE_SPAN: f32 = 0.5;

/// 一个中心在原点、尺寸为 `size` 的盒子，经 `place` 摆放。贴图按实际尺寸裁取，
/// 像素大小在各部件上一致。
fn solid(out: &mut Vec<Quad>, place: Mat4, size: [f32; 3], image: u16) {
    let half = Vec3::from(size) / 2.;
    let uvs = std::array::from_fn(|face| {
        let (_, r, u) = super::FACES[face];
        let span = |axis: [f32; 3]| {
            let len = (Vec3::from(axis).abs() * Vec3::from(size)).element_sum();
            (len / TILE_SPAN).clamp(1. / 16., 1.)
        };
        [0., 0., span(r), span(u)]
    });
    let mut six = Vec::with_capacity(6);
    push_box(
        &mut six,
        (-half).to_array(),
        half.to_array(),
        [image; 6],
        uvs,
    );
    out.extend(six.into_iter().map(|q| {
        Quad {
            pos: q
                .pos
                .map(|p| place.transform_point3(Vec3::from(p)).to_array()),
            normal: place
                .transform_vector3(Vec3::from(q.normal))
                .normalize_or_zero()
                .to_array(),
            ..q
        }
    }));
}

/// 从 `a` 到 `b` 的一根方条，横截面 `wide`（X）乘 `deep`。只用于 Y-Z 平面里的走向。
fn bar(out: &mut Vec<Quad>, a: Vec3, b: Vec3, wide: f32, deep: f32, image: u16) {
    let along = b - a;
    let turn = Mat4::from_rotation_x(along.z.atan2(along.y));
    let place = Mat4::from_translation((a + b) / 2.) * turn;
    solid(out, place, [wide, along.length(), deep], image);
}

#[cfg(test)]
mod tests;
