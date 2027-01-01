//! 画质与镜头子页：控件清单、读写设置值、禁用原因和撤销基准。只改设置值，应用到画面由桌面做。

use crate::settings::picture::{LensItem, QualityItem, QualityLevel, BUILTIN_PACK};
use crate::settings::{Settings, ShaderTier};

/// 子页。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sub {
    /// 高级画质。
    Quality,
    /// 镜头与摄影。
    Lens,
    /// 第六档「影视」及四轴扩展入口。
    Cinema,
    /// 物理相机曝光三角、测光与滤镜。
    Camera,
    /// 影视天气云。
    Clouds,
    /// 间接光与遮蔽。
    Gi,
    /// 独立七段调色台。
    Grade,
    /// 独立画面风格（Look）、夜视偏移、雾化泛光、HDR/CAS/颗粒与 3D LUT。
    Look,
    /// 物理材质与雨水。
    Materials,
    /// 光学镜头预设、自定义镜组与畸变/鱼眼/TAA 重建。
    Optics,
    /// 天文夜空。
    Sky,
    /// 复古摄像机。
    Tape,
    /// 影视水体。
    Water,
}

/// 分组还原的范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// 场景细节。
    Surface,
    /// 光照。
    Light,
    /// 全部镜头项。
    Lens,
    /// 全部物理相机项。
    Camera,
    /// 影视天气云。
    Clouds,
    /// 间接光与遮蔽。
    Gi,
    /// 独立七段调色台。
    Grade,
    /// 全部画面风格项。
    Look,
    /// 物理材质与雨水。
    Materials,
    /// 全部光学镜头预设项。
    Optics,
    /// 天文夜空。
    Sky,
    /// 复古摄像机。
    Tape,
    /// 影视水体。
    Water,
}

/// 镜头控件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Knob {
    /// 镜头风格。
    Style,
    /// 镜头质量。
    Quality,
    /// 曝光补偿。
    Exposure,
    /// 光晕强度。
    Glow,
    /// 暗角。
    Vignette,
    /// 景深样式。
    Depth,
    /// 对焦距离。
    Focus,
    /// 虚化量。
    Blur,
    /// 眩光类各项。
    Optics(LensItem),
    /// 物理相机控件。
    Camera(super::picture_camera::CameraKnob),
    /// 云形与散射。
    Clouds(super::picture_clouds::CloudKnob),
    /// 间接光与遮蔽。
    Gi(super::picture_gi::GiKnob),
    /// 独立七段调色台。
    Grade(super::picture_grade::GradeKnob),
    /// 画面风格控件。
    Look(super::picture_look::LookKnob),
    /// 物理材质与雨水。
    Materials(super::picture_materials::MaterialKnob),
    /// 光学镜头预设控件。
    OpticsLens(super::picture_optics::OpticsKnob),
    /// 天文夜空控件。
    Sky(super::picture_sky::SkyKnob),
    /// 复古摄像机参数。
    Tape(super::picture_analog::TapeKnob),
    /// 水面与水色。
    Water(super::picture_water::WaterKnob),
}

/// 子页控件与入口。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pic {
    /// 从画面页打开子页。
    Open(Sub),
    Tabs,
    Compare,
    /// 返回画面页。
    Back,
    /// 保留本次改动，作为新的撤销基准。
    Apply,
    /// 撤销到基准。
    Undo,
    /// 分组还原。
    Reset(Group),
    /// 一项画质。
    Item(QualityItem),
    /// 一项镜头设置。
    Knob(Knob),
}

/// 一项画质用不了单独调节的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemLock {
    /// 游戏还没做好。
    NotReady,
    /// 当前光影包没有。
    PackLacks,
    /// 当前设备做不到。
    DeviceLacks,
}

/// 撤销基准。植被和粒子不在画面快照里，单独记。
#[derive(Clone, Debug)]
pub(super) struct Baseline(Box<Settings>);

impl Baseline {
    pub(super) fn of(s: &Settings) -> Self {
        Self(Box::new(s.clone()))
    }

    pub(super) fn restore(&self, s: &mut Settings) {
        s.restore_picture(&self.0.picture_snapshot());
        s.ground_cover = self.0.ground_cover;
        s.particles = self.0.particles;
    }
}

/// 子页状态。
#[derive(Debug, Default)]
pub(super) struct PictureState {
    pub(super) sub: Option<Sub>,
    /// 拖动的控件及起点是否落在二维色轮区。
    pub(super) drag: Option<(Knob, bool)>,
    pub(super) base: Option<Baseline>,
    pub(super) comparison: Option<Baseline>,
    pub(super) section: usize,
    pub(super) nested: bool,
    /// 当前光影包和设备额外缺的项。
    pub(super) lacks: Vec<(QualityItem, ItemLock)>,
}

impl PictureState {
    /// 离开子页，已经做的改动保留。
    pub(super) fn close(&mut self) {
        self.sub = None;
        self.drag = None;
        self.base = None;
        self.comparison = None;
        self.section = 0;
        self.nested = false;
    }

    /// 只在建立基准时拷贝一次，绘制每个控件时直接借用。
    pub(super) fn before(&self) -> Option<&Settings> {
        self.base.as_ref().map(|b| b.0.as_ref())
    }

    pub(super) fn dirty(&self, s: &Settings) -> bool {
        self.before().is_some_and(|b| {
            b.ground_cover != s.ground_cover
                || b.particles != s.particles
                || (b != s && b.picture_snapshot() != s.picture_snapshot())
        })
    }

    pub(super) fn item_lock(&self, i: QualityItem) -> Option<ItemLock> {
        self.lacks
            .iter()
            .find(|(x, _)| *x == i)
            .map(|(_, why)| *why)
    }
}

/// 自带光影的低、标准档走轻量画法。
fn lite(s: &Settings) -> bool {
    s.shader_pack == BUILTIN_PACK && matches!(s.shaders, ShaderTier::Low | ShaderTier::Medium)
}

/// 轻量画法里这一项最高到哪一级。和渲染端的能力清单一致。
pub(super) fn lite_limit(i: QualityItem) -> QualityLevel {
    use QualityItem as I;
    match i {
        I::Shadows | I::CloudsFog | I::Water => QualityLevel::Medium,
        _ => QualityLevel::Off,
    }
}

/// 能调但要说明的情况：选的级别超过了轻量画法的上限。
pub(super) fn note_key(pic: Pic, s: &Settings) -> Option<&'static str> {
    if let Pic::Knob(Knob::Sky(k)) = pic {
        return k.note(s);
    }
    if matches!(pic, Pic::Open(Sub::Grade) | Pic::Knob(Knob::Grade(_)))
        && s.shader_pack == BUILTIN_PACK
        && matches!(
            s.shaders,
            ShaderTier::Basic | ShaderTier::Low | ShaderTier::Medium
        )
    {
        return Some("picture.status.grade_linear");
    }
    let Pic::Item(i) = pic else {
        return None;
    };
    (lite(s) && s.quality_level(i) > lite_limit(i)).then_some("picture.status.lite_cap")
}

/// 控件用不了时的原因键。存着的选择照常显示，不改写。
pub(super) fn lock_key(state: &PictureState, pic: Pic, s: &Settings) -> Option<&'static str> {
    match pic {
        Pic::Item(i) if lite(s) && lite_limit(i) == QualityLevel::Off => Some("picture.lock.lite"),
        Pic::Item(i) => state.item_lock(i).map(|why| match why {
            ItemLock::NotReady => "picture.lock.not_ready",
            ItemLock::PackLacks => "picture.lock.pack_lacks",
            ItemLock::DeviceLacks => "picture.lock.device_lacks",
        }),
        Pic::Knob(Knob::Tape(
            super::picture_analog::TapeKnob::Interlace | super::picture_analog::TapeKnob::Dropout,
        )) if s.accessibility.comfort => Some("picture.lock.comfort"),
        Pic::Knob(Knob::Depth | Knob::Focus | Knob::Blur | Knob::Optics(_))
            if s.accessibility.comfort =>
        {
            Some("picture.lock.comfort")
        }
        Pic::Knob(Knob::Focus | Knob::Blur) if !s.depth_blur => Some("picture.lock.needs_depth"),
        Pic::Knob(Knob::Camera(c)) => super::picture_camera::lock_key(c, s),
        Pic::Knob(Knob::Clouds(_)) => lock_key(state, Pic::Item(QualityItem::CloudsFog), s)
            .or_else(|| {
                (lite(s)
                    || s.shaders == ShaderTier::Basic
                    || s.quality_level(QualityItem::CloudsFog) != QualityLevel::Cinema)
                    .then_some("picture.lock.clouds")
            }),
        Pic::Knob(Knob::Gi(l)) => super::picture_gi::lock_key(l, s),
        Pic::Knob(Knob::Look(l)) => super::picture_look::lock_key(l, s),
        Pic::Knob(Knob::Materials(l)) => super::picture_materials::lock_key(l, s),
        Pic::Knob(Knob::OpticsLens(o)) => super::picture_optics::lock_key(o, s),
        Pic::Knob(Knob::Water(_)) => {
            lock_key(state, Pic::Item(QualityItem::Water), s).or_else(|| {
                (lite(s)
                    || s.shaders == ShaderTier::Basic
                    || s.quality_level(QualityItem::Water) != QualityLevel::Cinema)
                    .then_some("picture.lock.water")
            })
        }
        Pic::Compare if state.comparison.is_none() && !state.dirty(s) => Some("picture.lock.clean"),
        Pic::Apply | Pic::Undo if !state.dirty(s) => Some("picture.lock.clean"),
        _ => None,
    }
}
