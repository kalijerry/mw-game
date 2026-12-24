//! 全屏大地图领地区块叠加层、领地视图类型与点击圈地交互。
//!
//! 领地区块按队伍名稳健哈希分配低饱和填充与高对比描边，标牌带 `surface.hud` 衬底遵循 WCAG；
//! 左侧「领地与队伍」抽屉绘制拆至 `map_claims_drawer.rs`。

use super::hud::HudInfo;
use super::map_draw::{full_rect, pos, PIXEL};
use super::theme_bridge::{semibold_font, HudPalette};
use super::Overlay;
use egui::{Color32, Painter, Pos2, Rect, Stroke, StrokeKind};
use mw_map::Viewport;
use mw_ui::i18n::tr_args;
use mw_world::{coord, Coord, CHUNK_SIZE};

/// 单条领地区块矩形（世界方块坐标与队名）。
pub(super) type ClaimRow = (Coord, Coord, i32, i32, String);

/// 当前玩家所在队伍的只读摘要（供大地图「领地与队伍」抽屉展示）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct TeamSummary {
    pub team_id: u32,
    pub name: String,
    pub public: bool,
    pub used: u32,
    pub cap: u32,
    /// 成员列表：`(玩家编号, 是否成员；false 为访客)`。
    pub members: Vec<(u64, bool)>,
}

/// 缓存在内存中的领地地图层与队伍摘要。
#[derive(Clone, Debug, Default)]
pub(super) struct ClaimsView {
    pub rects: Vec<ClaimRow>,
    pub team: Option<TeamSummary>,
}

/// 按队伍名做 FNV-1a 稳健哈希，返回 `(低饱和填充色, 清晰描边色)`。
pub(super) fn team_colors(name: &str, is_light: bool) -> (Color32, Color32) {
    const DARK_BORDERS: [Color32; 6] = [
        Color32::from_rgb(0xE4, 0x8B, 0x3C),
        Color32::from_rgb(0x5A, 0xC2, 0x78),
        Color32::from_rgb(0x4A, 0xA3, 0xE8),
        Color32::from_rgb(0x35, 0xD2, 0xE0),
        Color32::from_rgb(0xAC, 0x90, 0xF2),
        Color32::from_rgb(0xE8, 0xB9, 0x3C),
    ];
    const LIGHT_BORDERS: [Color32; 6] = [
        Color32::from_rgb(0x9A, 0x4D, 0x10),
        Color32::from_rgb(0x1B, 0x6B, 0x36),
        Color32::from_rgb(0x17, 0x5C, 0x99),
        Color32::from_rgb(0x0A, 0x68, 0x73),
        Color32::from_rgb(0x5D, 0x3D, 0xB3),
        Color32::from_rgb(0x7D, 0x5A, 0x00),
    ];
    let hash = name.bytes().fold(2_166_136_261u32, |h, b| {
        (h ^ u32::from(b)).wrapping_mul(16_777_619)
    });
    let palette = if is_light {
        &LIGHT_BORDERS
    } else {
        &DARK_BORDERS
    };
    let border = palette[(hash as usize) % palette.len()];
    let alpha = if is_light { 58 } else { 52 };
    let fill = Color32::from_rgba_unmultiplied(border.r(), border.g(), border.b(), alpha);
    (fill, border)
}

impl Overlay {
    /// 判断屏幕坐标是否落在全屏地图侧栏或领地抽屉之上（避免点击按钮时误触发地图操作）。
    pub fn point_in_map_ui(&self, cursor: (f32, f32), screen: (f32, f32)) -> bool {
        let (x, y, w, h) = full_rect(screen);
        let rect = Rect::from_min_size(Pos2::new(x, y), egui::vec2(w, h));
        let pt = Pos2::new(cursor.0, cursor.1);
        self.sidebar_rect(rect).is_some_and(|r| r.contains(pt))
            || self
                .claims_drawer_rect(rect)
                .is_some_and(|r| r.contains(pt))
            || self.privacy_rect.get().is_some_and(|r| r.contains(pt))
    }

    /// 在全屏大地图区块网格之上绘制已同步的领地区块边界与队名标牌。
    pub(super) fn draw_claims_layer(
        &self,
        clip: &Painter,
        view: &Viewport,
        rect: Rect,
        pal: &HudPalette,
    ) {
        let rects = &self.claims.view().rects;
        if rects.is_empty() {
            return;
        }
        let mut labeled = std::collections::HashSet::new();
        for (bx, bz, bw, bh, name) in rects {
            let p0 = pos(*bx as f64, *bz as f64, view, rect.min, PIXEL);
            let p1 = pos(
                (*bx + coord(*bw)) as f64,
                (*bz + coord(*bh)) as f64,
                view,
                rect.min,
                PIXEL,
            );
            let cell = Rect::from_two_pos(p0, p1);
            if !cell.intersects(rect) {
                continue;
            }
            let (fill, border) = team_colors(name, pal.is_light);
            clip.rect_filled(cell, 0.0, fill);
            clip.rect_stroke(cell, 0.0, Stroke::new(1.5, border), StrokeKind::Inside);
            if cell.width() >= 22.0 && labeled.insert(name.as_str()) {
                let g = clip.layout_no_wrap(
                    name.clone(),
                    semibold_font(clip.ctx(), 11.0),
                    pal.text_primary,
                );
                let pill = Rect::from_center_size(cell.center(), g.size() + egui::vec2(8.0, 4.0));
                clip.rect_filled(pill, pal.r1, pal.surface_hud);
                clip.rect_stroke(pill, pal.r1, Stroke::new(1.0, border), StrokeKind::Inside);
                clip.galley(pill.min + egui::vec2(4.0, 2.0), g, pal.text_primary);
            }
        }
    }

    /// 圈地编辑模式下左键点击大地图区块：已圈则取消，未圈则圈地。
    pub fn toggle_claim_at_hover(&mut self, screen: (f32, f32), info: &HudInfo) -> Option<String> {
        let (wx, wz) = self.hover_world(screen.0, screen.1, info)?;
        let cx = (wx.floor() as Coord).div_euclid(coord(CHUNK_SIZE));
        let cz = (wz.floor() as Coord).div_euclid(coord(CHUNK_SIZE));
        let bx = cx * coord(CHUNK_SIZE);
        let bz = cz * coord(CHUNK_SIZE);
        let mine = self.claims.view().team.as_ref().map(|t| t.name.as_str());
        let already =
            self.claims.view().rects.iter().any(|(rx, rz, _, _, name)| {
                *rx == bx && *rz == bz && mine.is_none_or(|m| m == name)
            });
        let cmd = if already {
            format!("/unclaim {cx} {cz}")
        } else {
            format!("/claim {cx} {cz}")
        };
        if self.net.is_some() {
            self.claims.queue_remote(cmd);
        } else {
            self.claims.try_queue(&cmd);
        }
        let key = if already {
            "desk.map.claims_queued_unclaim"
        } else {
            "desk.map.claims_queued_claim"
        };
        Some(tr_args(
            key,
            &[("cx", &cx.to_string()), ("cz", &cz.to_string())],
        ))
    }
}
