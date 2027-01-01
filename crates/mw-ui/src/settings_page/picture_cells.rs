//! 画质与镜头子页的控件顺序、分区标题和语言键里的控件名。

use super::picture::{Group, Knob, Pic, Sub};
use super::Cell;
use crate::settings::picture::{LensItem, QualityItem};
use crate::settings::Field;

const fn item(i: QualityItem) -> Cell {
    Cell::Pic(Pic::Item(i))
}
const fn knob(k: Knob) -> Cell {
    Cell::Pic(Pic::Knob(k))
}
const fn optics(i: LensItem) -> Cell {
    knob(Knob::Optics(i))
}

const QUALITY_CELLS: &[Cell] = &[
    Cell::Field(Field::Shaders),
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    item(QualityItem::Shadows),
    item(QualityItem::CloudsFog),
    item(QualityItem::Water),
    item(QualityItem::MaterialDetail),
    Cell::Field(Field::GroundCover),
    Cell::Field(Field::Particles),
    Cell::Pic(Pic::Reset(Group::Surface)),
    item(QualityItem::IndirectLight),
    item(QualityItem::VoxelRange),
    item(QualityItem::VoxelReflection),
    item(QualityItem::LampShadows),
    item(QualityItem::HandLight),
    item(QualityItem::ActorShadows),
    Cell::Pic(Pic::Reset(Group::Light)),
];

const LENS_CELLS: &[Cell] = &[
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Reset(Group::Lens)),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    knob(Knob::Style),
    knob(Knob::Quality),
    knob(Knob::Exposure),
    knob(Knob::Glow),
    knob(Knob::Vignette),
    knob(Knob::Depth),
    knob(Knob::Focus),
    knob(Knob::Blur),
    optics(LensItem::Flare),
    optics(LensItem::Ghosts),
    optics(LensItem::LightSpots),
    optics(LensItem::Starburst),
    optics(LensItem::Halo),
    optics(LensItem::Dirt),
    optics(LensItem::HazeGlare),
    optics(LensItem::PointSpread),
];

impl Sub {
    pub(super) const fn cells(self) -> &'static [Cell] {
        match self {
            Self::Quality => QUALITY_CELLS,
            Self::Lens => LENS_CELLS,
            Self::Cinema => super::picture_cinema::CINEMA_CELLS,
            Self::Camera => super::picture_camera::CAMERA_CELLS,
            Self::Clouds => super::picture_clouds::CLOUDS_CELLS,
            Self::Gi => super::picture_gi::CELLS,
            Self::Grade => super::picture_grade::CELLS,
            Self::Look => super::picture_look::LOOK_CELLS,
            Self::Materials => super::picture_materials::MATERIALS_CELLS,
            Self::Optics => super::picture_optics::OPTICS_CELLS,
            Self::Sky => super::picture_sky::CELLS,
            Self::Tape => super::picture_analog::CELLS,
            Self::Water => super::picture_water::WATER_CELLS,
        }
    }
}

impl Pic {
    /// 插在这个控件前面的分区标题键。
    pub(super) const fn header(self) -> Option<&'static str> {
        if let Some(key) = super::picture_cinema::header(self) {
            return Some(key);
        }
        if let Some(key) = super::picture_analog::header(self) {
            return Some(key);
        }
        if let Some(key) = super::picture_camera::header(self) {
            return Some(key);
        }
        if let Some(key) = super::picture_gi::header(self) {
            return Some(key);
        }
        if let Some(key) = super::picture_materials::header(self) {
            return Some(key);
        }
        if let Self::Knob(Knob::Grade(g)) = self {
            return g.header();
        }
        if let Some(key) = super::picture_look::header(self) {
            return Some(key);
        }
        if let Some(key) = super::picture_optics::header(self) {
            return Some(key);
        }
        if let Some(key) = super::picture_water::header(self) {
            return Some(key);
        }
        match self {
            Self::Item(QualityItem::Shadows) => Some("picture.group.surface"),
            Self::Item(QualityItem::IndirectLight) => Some("picture.group.light"),
            Self::Knob(Knob::Style) => Some("picture.group.lens"),
            Self::Knob(Knob::Depth) => Some("picture.group.depth"),
            Self::Knob(Knob::Optics(LensItem::Flare)) => Some("picture.group.optics"),
            Self::Knob(Knob::Sky(k)) => k.header(),
            _ => None,
        }
    }
}

/// 语言键里用的控件名。
pub(super) fn name(pic: Pic) -> &'static str {
    if let Some(found) = super::picture_cinema::name(pic) {
        return found;
    }
    match pic {
        Pic::Open(Sub::Quality) => "open_quality",
        Pic::Open(Sub::Lens) => "open_lens",
        Pic::Open(Sub::Cinema) => "open_cinema",
        Pic::Open(Sub::Camera) => "open_camera",
        Pic::Open(Sub::Clouds) => "open_clouds",
        Pic::Open(Sub::Gi) => "open_gi",
        Pic::Open(Sub::Grade) => "open_grade",
        Pic::Open(Sub::Look) => "open_look",
        Pic::Open(Sub::Materials) => "open_materials",
        Pic::Open(Sub::Optics) => "open_optics",
        Pic::Open(Sub::Sky) => "open_sky",
        Pic::Open(Sub::Tape) => "open_tape",
        Pic::Open(Sub::Water) => "open_water",
        Pic::Tabs => "pages",
        Pic::Compare => "compare",
        Pic::Back => "back",
        Pic::Apply => "apply",
        Pic::Undo => "undo",
        Pic::Reset(Group::Surface) => "reset_surface",
        Pic::Reset(Group::Light) => "reset_light",
        Pic::Reset(Group::Lens) => "reset_lens",
        Pic::Reset(Group::Camera) => "reset_camera",
        Pic::Reset(Group::Clouds) => "reset_clouds",
        Pic::Reset(Group::Gi) => "reset_gi",
        Pic::Reset(Group::Grade) => "reset_grade",
        Pic::Reset(Group::Look) => "reset_look",
        Pic::Reset(Group::Materials) => "reset_materials",
        Pic::Reset(Group::Optics) => "reset_optics",
        Pic::Reset(Group::Sky) => "reset_sky",
        Pic::Reset(Group::Tape) => "reset_tape",
        Pic::Reset(Group::Water) => "reset_water",
        Pic::Item(i) => match i {
            QualityItem::Shadows => "shadows",
            QualityItem::CloudsFog => "clouds_fog",
            QualityItem::Water => "water",
            QualityItem::MaterialDetail => "material_detail",
            QualityItem::VoxelRange => "voxel_range",
            QualityItem::VoxelReflection => "voxel_reflection",
            QualityItem::LampShadows => "lamp_shadows",
            QualityItem::IndirectLight => "indirect_light",
            QualityItem::HandLight => "hand_light",
            QualityItem::ActorShadows => "actor_shadows",
        },
        Pic::Knob(k) => match k {
            Knob::Style => "style",
            Knob::Quality => "lens_quality",
            Knob::Exposure => "exposure",
            Knob::Glow => "glow",
            Knob::Vignette => "vignette",
            Knob::Depth => "depth",
            Knob::Focus => "focus",
            Knob::Blur => "blur",
            Knob::Optics(i) => match i {
                LensItem::Flare => "flare",
                LensItem::Ghosts => "ghosts",
                LensItem::LightSpots => "light_spots",
                LensItem::Starburst => "starburst",
                LensItem::Halo => "halo",
                LensItem::Dirt => "dirt",
                LensItem::HazeGlare => "haze_glare",
                LensItem::PointSpread => "point_spread",
            },
            Knob::Camera(c) => super::picture_camera::name(c),
            Knob::Clouds(l) => super::picture_clouds::name(l),
            Knob::Gi(k) => super::picture_gi::name(k),
            Knob::Grade(g) => g.name,
            Knob::Look(l) => super::picture_look::name(l),
            Knob::Materials(l) => super::picture_materials::name(l),
            Knob::OpticsLens(k) => super::picture_optics::name(k),
            Knob::Sky(k) => k.name(),
            Knob::Tape(k) => super::picture_analog::name(k),
            Knob::Water(w) => super::picture_water::name(w),
        },
    }
}
