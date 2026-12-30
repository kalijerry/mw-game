//! 6 群系村庄静态建筑排布模板数据。
//! 每套模板均覆盖全部六类功能建筑，并在局部坐标系中预留主干道与最小净间隔。

use super::Facing;
use crate::village_styles::{BuildingKind as B, VillageStyle, WorkstationKind as W};
use mw_coord::Coord;

/// 模板中的单个相对地块定义（未旋转前的局部坐标）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlotTemplate {
    /// 建筑类别。
    pub kind: B,
    /// 局部最小 X 偏移（相对广场中心）。
    pub x: Coord,
    /// 局部最小 Z 偏移（相对广场中心）。
    pub z: Coord,
    /// 局部 X 宽度。
    pub width: Coord,
    /// 局部 Z 深度。
    pub depth: Coord,
    /// 局部朝向。
    pub facing: Facing,
    /// 床位配额。
    pub beds: u16,
    /// 关联工位方块。
    pub workstation: Option<W>,
}

macro_rules! p {
    ($k:ident, $x:expr, $z:expr, $w:expr, $d:expr, $f:ident, $b:expr, None) => {
        PlotTemplate {
            kind: B::$k,
            x: $x,
            z: $z,
            width: $w,
            depth: $d,
            facing: Facing::$f,
            beds: $b,
            workstation: None,
        }
    };
    ($k:ident, $x:expr, $z:expr, $w:expr, $d:expr, $f:ident, $b:expr, $ws:ident) => {
        PlotTemplate {
            kind: B::$k,
            x: $x,
            z: $z,
            width: $w,
            depth: $d,
            facing: Facing::$f,
            beds: $b,
            workstation: Some(W::$ws),
        }
    };
}

const MEADOW_TPL: [PlotTemplate; 9] = [
    p!(BellPlaza, -3, -3, 7, 7, South, 0, None),
    p!(Dwelling, -11, -11, 6, 6, South, 2, None),
    p!(Dwelling, 6, -11, 6, 6, South, 2, None),
    p!(Dwelling, -11, 6, 6, 6, North, 2, None),
    p!(Farmland, 6, 6, 7, 6, North, 0, Composter),
    p!(Smithy, -21, -11, 7, 6, South, 0, BlastFurnace),
    p!(Library, 15, -11, 7, 6, South, 0, Lectern),
    p!(LivestockPen, -21, 6, 7, 6, North, 0, Smoker),
    p!(Farmland, 16, 6, 6, 6, North, 0, Composter),
];

const DESERT_TPL: [PlotTemplate; 8] = [
    p!(BellPlaza, -3, -3, 7, 7, South, 0, None),
    p!(Dwelling, -10, -11, 5, 6, South, 2, None),
    p!(Dwelling, 6, -11, 5, 6, South, 2, None),
    p!(Dwelling, -10, 6, 5, 6, North, 2, None),
    p!(Farmland, 6, 6, 6, 6, North, 0, Composter),
    p!(Smithy, -19, -11, 6, 6, South, 0, SmithingTable),
    p!(Library, 14, -11, 6, 6, South, 0, CartographyTable),
    p!(LivestockPen, -19, 6, 6, 6, North, 0, Loom),
];

const SAVANNA_TPL: [PlotTemplate; 8] = [
    p!(BellPlaza, -3, -3, 7, 7, South, 0, None),
    p!(Dwelling, -11, -11, 6, 6, South, 2, None),
    p!(Dwelling, 6, -11, 6, 6, South, 2, None),
    p!(LivestockPen, -12, 6, 7, 6, North, 0, Loom),
    p!(Farmland, 6, 6, 7, 6, North, 0, Composter),
    p!(Smithy, -20, -11, 6, 6, South, 0, Grindstone),
    p!(Library, 15, -11, 6, 6, South, 0, Lectern),
    p!(LivestockPen, 16, 6, 7, 6, North, 0, Smoker),
];

const TAIGA_TPL: [PlotTemplate; 9] = [
    p!(BellPlaza, -3, -3, 7, 7, South, 0, None),
    p!(Dwelling, -11, -11, 6, 6, South, 2, None),
    p!(Dwelling, 6, -11, 6, 6, South, 2, None),
    p!(Dwelling, -11, 6, 6, 6, North, 2, None),
    p!(Farmland, 6, 6, 6, 6, North, 0, Composter),
    p!(Smithy, -21, -11, 7, 6, South, 0, BlastFurnace),
    p!(Library, 15, -11, 6, 6, South, 0, Lectern),
    p!(LivestockPen, -20, 6, 6, 6, North, 0, Barrel),
    p!(Smithy, 15, 6, 6, 6, North, 0, Stonecutter),
];

const SNOWFIELD_TPL: [PlotTemplate; 9] = [
    p!(BellPlaza, -3, -3, 7, 7, South, 0, None),
    p!(Dwelling, -11, -11, 6, 6, South, 2, None),
    p!(Dwelling, 6, -11, 6, 6, South, 2, None),
    p!(Dwelling, -11, 6, 6, 6, North, 2, None),
    p!(Farmland, 6, 6, 6, 6, North, 0, Composter),
    p!(Smithy, -20, -11, 6, 6, South, 0, BlastFurnace),
    p!(Library, 15, -11, 7, 6, South, 0, Lectern),
    p!(LivestockPen, -20, 6, 6, 6, North, 0, Cauldron),
    p!(Library, 15, 6, 6, 6, North, 0, BrewingStand),
];

const AUTUMN_TPL: [PlotTemplate; 8] = [
    p!(BellPlaza, -3, -3, 7, 7, South, 0, None),
    p!(Dwelling, -11, -11, 6, 6, South, 2, None),
    p!(Dwelling, 6, -11, 6, 6, South, 2, None),
    p!(Farmland, -12, 6, 7, 6, North, 0, Composter),
    p!(Farmland, 6, 6, 7, 6, North, 0, Composter),
    p!(Smithy, -20, -11, 6, 6, South, 0, FletchingTable),
    p!(Library, 15, -11, 7, 6, South, 0, Lectern),
    p!(LivestockPen, 16, 6, 6, 6, North, 0, Smoker),
];

/// 返回指定群系风格对应的静态建筑排布模板。
pub const fn style_templates(style: VillageStyle) -> &'static [PlotTemplate] {
    match style {
        VillageStyle::Meadow => &MEADOW_TPL,
        VillageStyle::Desert => &DESERT_TPL,
        VillageStyle::Savanna => &SAVANNA_TPL,
        VillageStyle::Taiga => &TAIGA_TPL,
        VillageStyle::Snowfield => &SNOWFIELD_TPL,
        VillageStyle::AutumnGrove => &AUTUMN_TPL,
    }
}
