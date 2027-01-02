//! 设置页的页签表和控件种类。

use super::interface_rows::INTERFACE;
use super::lighting::LIGHTING;
use super::picture::Pic;
use crate::settings::{Field, Renderer};

/// 页签：名称和这一页的控件（画面页按 4 大分组顺序排列，辅助页接入减弱动态效果）。
pub const TABS: [(&str, &[Cell]); 7] = [
    (
        "settings.tab.graphics",
        &[
            // ① 视距与世界
            Cell::Field(Field::RenderDistance),
            Cell::Field(Field::DetailDistance),
            Cell::Field(Field::SimulationDistance),
            Cell::Field(Field::Fov),
            Cell::Field(Field::BushyLeaves),
            Cell::Field(Field::GroundCover),
            Cell::Field(Field::BasicHorizon),
            // ② 材质与粒子
            Cell::Field(Field::BlockPack),
            Cell::Field(Field::TextureSize),
            Cell::Field(Field::Particles),
            // ③ 超分与帧生成
            Cell::Field(Field::RenderScale),
            Cell::Field(Field::Upscale),
            #[cfg(target_os = "windows")]
            Cell::Field(Field::UpscaleMethod),
            Cell::Field(Field::Sharpness),
            Cell::Field(Field::FrameGen),
            // ④ 帧率与测试
            Cell::Field(Field::Vsync),
            Cell::Field(Field::FpsCap),
            Cell::Field(Field::ShowFps),
            Cell::Field(Field::Occlusion),
            Cell::PerfTest,
        ],
    ),
    ("settings.tab.lighting", LIGHTING),
    (
        "settings.tab.controls",
        &[Cell::Field(Field::Sensitivity), Cell::Keys, Cell::PadBinds],
    ),
    (
        "settings.tab.accessibility",
        &[
            Cell::Field(Field::SneakMode),
            Cell::Field(Field::SprintMode),
            Cell::Field(Field::InvertMouseY),
            Cell::Field(Field::InvertPadY),
            Cell::Field(Field::Comfort),
            Cell::Field(Field::ReducedMotion),
            Cell::Field(Field::Subtitles),
            Cell::Field(Field::SprintFov),
            Cell::Field(Field::VehicleTilt),
            Cell::Field(Field::BlastShake),
            Cell::Field(Field::ToggleAttack),
            Cell::Field(Field::ToggleUse),
            Cell::Field(Field::StickDeadzone),
            Cell::Field(Field::TriggerThreshold),
        ],
    ),
    (
        "settings.tab.audio",
        &[
            Cell::Field(Field::Volume),
            Cell::Field(Field::MuteUnfocused),
            Cell::Field(Field::SpatialAudio),
            Cell::Field(Field::AudioMusic),
            Cell::Field(Field::MusicGap),
            Cell::Field(Field::AudioAmbient),
            Cell::Field(Field::AudioBlocks),
            Cell::Field(Field::AudioMovement),
            Cell::Field(Field::AudioCreatures),
            Cell::Field(Field::AudioUi),
            Cell::SoundMute,
        ],
    ),
    ("settings.tab.interface", INTERFACE),
    (
        "settings.tab.dev",
        &[
            Cell::Field(Field::DevTools),
            Cell::Field(Field::ThreadAuto),
            Cell::Field(Field::SimThreads),
            Cell::Field(Field::ChunkThreads),
        ],
    ),
];

/// 一页里的一个控件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cell {
    /// 滑条、开关或分段器。
    Field(Field),
    /// 打开按键设置。
    Keys,
    /// 打开手柄按键设置。
    PadBinds,
    /// 打开单独静音列表。
    SoundMute,
    /// 打开性能测试页。
    PerfTest,
    /// 打开光影包页。
    ShaderPacks,
    /// 一张渲染器卡片。
    Renderer(Renderer),
    /// 改动要重启才生效的提示和重启按钮，跟在对应的选项后面。
    Restart(Pending),
    /// 画质固定的渲染器，用一行字代替画质选项。
    FixedLook,
    /// 画质与镜头子页里的控件和入口。
    Pic(Pic),
}

/// 等着重启的是哪一类改动。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pending {
    /// 换了渲染器。
    Renderer,
    /// 换了图形接口或硬件灯光遮挡。
    Device,
}
