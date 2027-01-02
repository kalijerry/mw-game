//! 设置页分组元数据、控件形态分类（Toggle / 分段器 / 滑块）与说明栏文案查询。

use super::{Cell, Entry};
use crate::draw::IconKind;
use crate::settings::{Field, GraphicsBackend, Settings, UiStyle, UpscaleMethod};

/// 设置项呈现的控件形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ControlKind {
    /// 布尔滑动胶囊 Toggle 开关。
    Toggle,
    /// 2–5 档互斥分段选择器。
    Segmented,
    /// 连续或长档位刻度滑块 + 等宽数字读数。
    Slider,
}

/// 设置项生效时机徽标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum EffectBadge {
    /// 下次进入世界时生效。
    NextWorld,
    /// 重启游戏后生效。
    NextStart,
}

impl EffectBadge {
    /// 返回徽标对应的本地化文案键。
    pub(super) const fn label_key(self) -> &'static str {
        match self {
            Self::NextWorld => "settings.badge.next_world",
            Self::NextStart => "settings.badge.next_start",
        }
    }
}

/// 返回各设置页签对应的语义图标。
pub(super) const fn tab_icon(tab: usize) -> IconKind {
    match tab {
        0 => IconKind::Gear,
        1 => IconKind::Process,
        2 => IconKind::Info,
        3 => IconKind::Power,
        4 => IconKind::Menu,
        _ => IconKind::Vault,
    }
}

/// 返回需要插在指定控件之前的分区小标题键。
pub(super) fn section_header_before(
    tab: usize,
    entry: &Entry,
    prev: Option<&Entry>,
) -> Option<&'static str> {
    match (tab, entry) {
        (0, Entry::Cell(Cell::Pic(pic))) => pic.header(),
        (0, Entry::Cell(Cell::Field(Field::RenderDistance))) => Some("settings.group.view"),
        (0, Entry::Cell(Cell::Field(Field::Shaders))) => Some("settings.group.shading"),
        (0, Entry::Cell(Cell::Field(Field::RenderScale))) => Some("settings.group.upscale"),
        (0, Entry::Cell(Cell::Field(Field::Vsync))) => Some("settings.group.fps"),
        (1, Entry::Cell(Cell::Field(Field::Sensitivity))) => Some("settings.group.input"),
        (2, Entry::Cell(Cell::Field(Field::SneakMode))) => Some("settings.group.assist"),
        (2, Entry::Cell(Cell::Field(Field::Comfort))) => Some("settings.group.motion"),
        (2, Entry::Cell(Cell::Field(Field::StickDeadzone))) => Some("settings.group.pad_tuning"),
        (3, Entry::Cell(Cell::Field(Field::Volume))) => Some("settings.group.audio_levels"),
        (3, Entry::Device(_)) if !matches!(prev, Some(Entry::Device(_))) => {
            Some("settings.group.audio_devices")
        }
        (4, Entry::Cell(Cell::Field(Field::GuiScale))) => Some("settings.group.ui_look"),
        (4, Entry::Cell(Cell::Field(Field::PrivacyMode))) => Some("settings.group.privacy"),
        (4, Entry::Cell(Cell::Field(Field::MapMark(_))))
            if !matches!(prev, Some(Entry::Cell(Cell::Field(Field::MapMark(_))))) =>
        {
            Some("settings.group.map_marks")
        }
        (4, Entry::Cell(Cell::Field(Field::MapInfo(crate::settings::InfoField::Coords)))) => {
            Some("settings.group.map_info")
        }
        (4, Entry::Cell(Cell::Field(Field::Minimap(crate::settings::MiniField::Round)))) => {
            Some("settings.group.minimap")
        }
        (5, Entry::Cell(Cell::Field(Field::DevTools))) => Some("settings.group.dev_tools"),
        _ => None,
    }
}

/// 判断字段在设置页中应采用 Toggle、分段器还是滑块。
pub(super) fn control_kind(f: Field) -> ControlKind {
    match f {
        Field::UiStyle
        | Field::UiBrightness
        | Field::Shaders
        | Field::GraphicsBackend
        | Field::UpscaleMethod
        | Field::Particles
        | Field::SceneHints
        | Field::GroundCover
        | Field::SneakMode
        | Field::SprintMode
        | Field::Language => ControlKind::Segmented,
        _ if Settings::is_toggle(f) => ControlKind::Toggle,
        _ => ControlKind::Slider,
    }
}

/// 字段当前是否处于锁定态；若锁定则返回面向玩家的解释文案。
pub(super) fn lock_reason(f: Field, s: &Settings) -> Option<String> {
    if f == Field::Sharpness
        && s.upscale.temporal()
        && matches!(
            s.upscale.active_method,
            Some(UpscaleMethod::XessSr | UpscaleMethod::NssMid)
        )
    {
        return Some(crate::i18n::tr("settings.lock.upscale_sharpness"));
    }
    if f == Field::UiBrightness && s.appearance.style == UiStyle::Classic {
        return Some(crate::i18n::tr("settings.lock.classic_brightness"));
    }
    if f == Field::UiBrightness && s.appearance.style == UiStyle::Glass {
        return Some(crate::i18n::tr("settings.lock.glass_brightness"));
    }
    None
}

/// 字段的生效时机徽标。
pub(super) fn effect_badge(f: Field) -> Option<EffectBadge> {
    match f {
        Field::GraphicsBackend | Field::UpscaleMethod | Field::LampRayQuery => {
            Some(EffectBadge::NextStart)
        }
        Field::BlockPack
        | Field::TextureSize
        | Field::ThreadAuto
        | Field::SimThreads
        | Field::ChunkThreads => Some(EffectBadge::NextWorld),
        _ => None,
    }
}

/// 返回底部说明栏文本及可选徽标/告警标识。
pub(super) fn describe_entry(
    tab: usize,
    entry: Option<&Entry>,
    s: &Settings,
) -> (String, Option<EffectBadge>, bool) {
    let Some(entry) = entry else {
        return (crate::i18n::tr("settings.desc.default"), None, false);
    };
    match entry {
        Entry::Cell(Cell::Field(f)) => {
            if let Some(reason) = lock_reason(*f, s) {
                return (reason, effect_badge(*f), true);
            }
            if *f == Field::DepthBlur && s.accessibility.comfort {
                return (crate::i18n::tr("settings.lock.comfort_blur"), None, true);
            }
            let key = match *f {
                Field::GraphicsBackend if cfg!(target_os = "macos") => "settings.desc.native_metal",
                Field::GraphicsBackend
                    if s.graphics_backend.for_platform() == GraphicsBackend::NativePipeline =>
                {
                    "settings.desc.native_pipeline"
                }
                Field::GraphicsBackend => "settings.desc.graphics_backend",
                Field::Shaders
                | Field::LampRayQuery
                | Field::Glow
                | Field::GlobalLight
                | Field::DepthBlur
                | Field::RenderScale
                | Field::Upscale
                | Field::UpscaleMethod
                | Field::Sharpness
                | Field::FrameGen
                    if s.native_pipeline_active() =>
                {
                    "settings.desc.native_preserved"
                }
                Field::LampRayQuery => "settings.desc.lamp_ray_query",
                Field::UpscaleMethod
                    if s.upscale.method == UpscaleMethod::NssMid && s.upscale.scale() < 50 =>
                {
                    "settings.desc.upscale_min_scale"
                }
                Field::UpscaleMethod => "settings.desc.upscale_method",
                Field::ReducedMotion => "settings.desc.reduced_motion",
                Field::Subtitles => "settings.desc.subtitles",
                Field::MusicGap => "settings.desc.music_gap",
                Field::ImprovedFog => "settings.desc.improved_fog",
                Field::PrivacyMode => "settings.desc.privacy_mode",
                Field::KeepDeathHistory => "settings.desc.keep_death_history",
                Field::RenderDistance
                | Field::DetailDistance
                | Field::SimulationDistance
                | Field::Fov
                | Field::BushyLeaves
                | Field::GroundCover => "settings.desc.view",
                Field::Shaders
                | Field::BlockPack
                | Field::TextureSize
                | Field::Particles
                | Field::Glow
                | Field::GlobalLight
                | Field::DepthBlur => "settings.desc.shading",
                Field::RenderScale | Field::Upscale | Field::Sharpness | Field::FrameGen => {
                    "settings.desc.upscale"
                }
                Field::Vsync | Field::FpsCap | Field::ShowFps => "settings.desc.fps",
                Field::Occlusion => "settings.desc.occlusion",
                Field::BasicHorizon => "settings.desc.basic_horizon",
                _ => tab_desc_key(tab),
            };
            (crate::i18n::tr(key), effect_badge(*f), false)
        }
        // 子页控件的说明由 `picture_ui` 给出。
        Entry::Cell(Cell::Pic(_)) => (String::new(), None, false),
        Entry::Cell(Cell::ShaderPacks) => (crate::i18n::tr("shaderpack.desc"), None, false),
        Entry::Cell(Cell::PerfTest) => (crate::i18n::tr("settings.desc.fps"), None, false),
        Entry::Cell(Cell::Keys | Cell::PadBinds) => {
            (crate::i18n::tr("settings.desc.controls"), None, false)
        }
        Entry::Cell(Cell::SoundMute) | Entry::Device(_) => {
            (crate::i18n::tr("settings.desc.audio"), None, false)
        }
    }
}

const fn tab_desc_key(tab: usize) -> &'static str {
    match tab {
        0 => "settings.desc.view",
        1 => "settings.desc.controls",
        2 => "settings.desc.accessibility",
        3 => "settings.desc.audio",
        4 => "settings.desc.interface",
        _ => "settings.desc.dev",
    }
}
