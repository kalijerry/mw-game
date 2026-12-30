//! 设置页响应式布局几何与分组表定义（桌面左侧导航栏 / Compact 顶部页签 + 分区行模型）。

use super::interface_rows::INTERFACE;
use super::sections::section_header_before;
use super::Entry;
use crate::draw::Rect;
use crate::settings::{Field, FIELDS};
use crate::theme::PAD;
use crate::tokens::Breakpoint;

/// 页签：名称和这一页的控件（图形页按 4 大分组顺序排列，辅助页接入减弱动态效果）。
pub const TABS: [(&str, &[Cell]); 6] = [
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
            // ② 光影与材质
            Cell::Field(Field::Shaders),
            #[cfg(any(target_os = "windows", target_os = "macos"))]
            Cell::Field(Field::GraphicsBackend),
            Cell::Field(Field::BlockPack),
            Cell::Field(Field::TextureSize),
            Cell::Field(Field::Particles),
            Cell::Field(Field::Glow),
            Cell::Field(Field::GlobalLight),
            Cell::Field(Field::DepthBlur),
            Cell::Field(Field::ImprovedFog),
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
}

/// 表单视口内的一行排布（分组标题行或包含 1–2 个控件的内容行）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum FormRow {
    /// 分区小标题键。
    Header(&'static str),
    /// 内容行：保存本行对应的 `entries` 下标列表（长度 1 或 2）。
    Items(Vec<usize>),
}

pub(super) const ROW_H: f32 = 42.0;
pub(super) const HEADER_H: f32 = 24.0;
pub(super) const GAP: f32 = 10.0;
const HEAD_H: f32 = 36.0;
const SIDEBAR_W: f32 = 136.0;
const TABS_H: f32 = 28.0;
const DESC_H: f32 = 40.0;
const FOOT_H: f32 = 34.0;
pub(super) const BAR_W: f32 = 6.0;
/// 双列分界：内容视口至少这么宽才排两列。
const MIN_TWO_COL_W: f32 = 440.0;
const PREVIEW_W: f32 = 206.0;

/// 当前窗口大小下的设置页几何。
pub(super) struct Geometry {
    pub(super) breakpoint: Breakpoint,
    pub(super) sidebar: bool,
    pub(super) panel: Rect,
    pub(super) tabs: Vec<Rect>,
    pub(super) viewport: Rect,
    pub(super) preview: Option<Rect>,
    pub(super) cols: usize,
    pub(super) cell_w: f32,
    pub(super) desc_rect: Rect,
    pub(super) done: Rect,
}

pub(super) fn is_audio_tab(tab: usize) -> bool {
    TABS.get(tab)
        .is_some_and(|(key, _)| *key == "settings.tab.audio")
}

/// 把一页的条目按分组标题和列数切分为表单行，并返回 `(行列表, 每行顶端偏移, 内容总高度)`。
pub(super) fn build_rows(
    tab: usize,
    entries: &[Entry],
    cols: usize,
) -> (Vec<FormRow>, Vec<f32>, f32) {
    let mut rows = Vec::new();
    let mut current: Vec<usize> = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        let prev = i.checked_sub(1).and_then(|p| entries.get(p));
        if let Some(hdr) = section_header_before(tab, entry, prev) {
            if !current.is_empty() {
                rows.push(FormRow::Items(std::mem::take(&mut current)));
            }
            rows.push(FormRow::Header(hdr));
        }
        let full_width = matches!(entry, Entry::Device(_));
        if full_width {
            if !current.is_empty() {
                rows.push(FormRow::Items(std::mem::take(&mut current)));
            }
            rows.push(FormRow::Items(vec![i]));
            continue;
        }
        current.push(i);
        if current.len() >= cols {
            rows.push(FormRow::Items(std::mem::take(&mut current)));
        }
    }
    if !current.is_empty() {
        rows.push(FormRow::Items(current));
    }
    let mut offsets = Vec::with_capacity(rows.len());
    let mut y = 0.0;
    for row in &rows {
        offsets.push(y);
        y += match row {
            FormRow::Header(_) => HEADER_H,
            FormRow::Items(_) => ROW_H,
        };
    }
    (rows, offsets, y)
}

pub(super) fn geometry(size: (f32, f32), show_preview: bool) -> Geometry {
    let bp = Breakpoint::from_size(size.0, size.1);
    let sidebar = bp != Breakpoint::Compact && size.0 >= 760.0;
    let max_w = if !sidebar {
        524.0
    } else if bp == Breakpoint::Wide {
        720.0
    } else {
        672.0
    };
    let width = (size.0 - 20.0).clamp(240.0, max_w).min(size.0.max(120.0));
    let height = (size.1 - 20.0).clamp(240.0, 620.0).min(size.1.max(200.0));
    let panel = Rect::new(
        ((size.0 - width) / 2.0).floor().max(0.0),
        ((size.1 - height) / 2.0).floor().max(0.0),
        width,
        height,
    );
    let body_top = panel.y + HEAD_H;
    let done_h = if bp == Breakpoint::Compact {
        32.0
    } else {
        FOOT_H - 2.0
    };
    let desc_h = if bp == Breakpoint::Compact {
        34.0
    } else {
        DESC_H
    };
    let done_w = (120.0f32).min(width - 2.0 * PAD);
    let done = Rect::new(
        panel.right() - PAD - done_w,
        panel.bottom() - PAD - done_h,
        done_w,
        done_h,
    );
    let desc_rect = Rect::new(
        panel.x + PAD,
        done.y - desc_h - 6.0,
        (width - 2.0 * PAD).max(80.0),
        desc_h,
    );
    let (tabs, mut viewport) = if sidebar {
        let nav_x = panel.x + PAD;
        let tabs = (0..TABS.len())
            .map(|i| Rect::new(nav_x, body_top + i as f32 * 36.0, SIDEBAR_W, 32.0))
            .collect();
        let vp_x = nav_x + SIDEBAR_W + 12.0;
        let vp_w = (panel.right() - PAD - vp_x - BAR_W - 4.0).max(120.0);
        let vp_h = (desc_rect.y - body_top - 8.0).max(60.0);
        (tabs, Rect::new(vp_x, body_top, vp_w, vp_h))
    } else {
        let tab_w = (width - 2.0 * PAD) / TABS.len() as f32;
        let tabs = (0..TABS.len())
            .map(|i| {
                Rect::new(
                    panel.x + PAD + i as f32 * tab_w,
                    body_top,
                    (tab_w - 3.0).max(20.0),
                    TABS_H,
                )
            })
            .collect();
        let vp_y = body_top + TABS_H + 8.0;
        let vp_w = (width - 2.0 * PAD - BAR_W - 4.0).max(120.0);
        let vp_h = (desc_rect.y - vp_y - 6.0).max(60.0);
        (tabs, Rect::new(panel.x + PAD, vp_y, vp_w, vp_h))
    };
    let preview = (show_preview && sidebar).then(|| {
        viewport.w -= PREVIEW_W + GAP;
        Rect::new(
            viewport.right() + BAR_W + 4.0 + GAP,
            viewport.y,
            PREVIEW_W,
            viewport.h.min(322.0),
        )
    });
    let cols = if viewport.w >= MIN_TWO_COL_W { 2 } else { 1 };
    let cell_w = ((viewport.w - GAP * (cols as f32 - 1.0)) / cols as f32).max(100.0);
    Geometry {
        breakpoint: bp,
        sidebar,
        panel,
        tabs,
        viewport,
        preview,
        cols,
        cell_w,
        desc_rect,
        done,
    }
}

pub(super) fn label(f: Field) -> String {
    FIELDS
        .iter()
        .find(|x| x.0 == f)
        .map_or_else(String::new, |x| crate::i18n::tr(x.1))
}
