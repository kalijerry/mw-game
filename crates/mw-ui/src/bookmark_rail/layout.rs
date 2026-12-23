//! 左侧收藏栏行几何与命中区计算，供绘制、事件和悬停提示共用一份坐标。

use mw_items::{BookmarkEntry, BookmarkStore, GroupMode};

use crate::draw::Rect;

pub(crate) const HEADER_H: f32 = 26.0;
pub(crate) const GROUP_H: f32 = 26.0;
pub(crate) const ENTRY_H: f32 = 30.0;
pub(crate) const UNDO_H: f32 = 30.0;
pub(crate) const IMPORT_H: f32 = 36.0;
pub(crate) const TOUCH_IMPORT_H: f32 = 44.0;
pub(crate) const STRIP_W: f32 = 4.0;
pub(crate) const BTN: f32 = 18.0;
pub(crate) const GAP: f32 = 4.0;
pub(crate) const COMPACT_W: f32 = 152.0;

pub(crate) struct GroupLayout {
    pub group_idx: usize,
    pub group_id: String,
    pub strip: Rect,
    pub header: Rect,
    pub chain_btn: Option<Rect>,
    pub pin_btn: Option<Rect>,
    pub mode_btn: Rect,
    pub export_btn: Rect,
    pub dec_btn: Option<Rect>,
    pub count_rect: Option<Rect>,
    pub inc_btn: Option<Rect>,
    pub del_btn: Rect,
    pub entries: Vec<EntryLayout>,
}

pub(crate) struct EntryLayout {
    pub entry_idx: usize,
    pub row: Rect,
    pub icon: Rect,
    pub craft_btn: Option<Rect>,
    pub dec_btn: Rect,
    pub count_rect: Rect,
    pub inc_btn: Rect,
}

pub(crate) struct RailLayout {
    pub body: Rect,
    pub header: Rect,
    pub new_group_btn: Rect,
    pub close_btn: Option<Rect>,
    pub viewport: Rect,
    pub max_scroll: f32,
    pub groups: Vec<GroupLayout>,
    pub import_btn: Rect,
    pub undo_bar: Option<(Rect, Rect)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum RailHit {
    NewGroup,
    CloseDrawer,
    ImportPreset,
    UndoDelete,
    GroupStrip(String),
    GroupToggle(String),
    GroupChainCraft(String),
    GroupPinHud(String),
    GroupMode(String),
    GroupExport(String),
    GroupDec(String),
    GroupCount(String),
    GroupInc(String),
    GroupDelete(String),
    EntryCraft(String, usize),
    EntryDec(String, usize),
    EntryCount(String, usize),
    EntryInc(String, usize),
    EntryRow(String, usize),
}

pub(crate) fn build(
    body: Rect,
    store: &BookmarkStore,
    scroll: f32,
    has_undo: bool,
    is_drawer: bool,
    touch: bool,
) -> RailLayout {
    let header = Rect::new(
        body.x + 4.0,
        body.y + 4.0,
        (body.w - 8.0).max(0.0),
        HEADER_H,
    );
    let close_btn = is_drawer.then(|| Rect::new(header.right() - BTN, header.y + 4.0, BTN, BTN));
    let new_x = close_btn.map_or(header.right() - BTN, |c| c.x - BTN - 2.0);
    let new_group_btn = Rect::new(new_x, header.y + 4.0, BTN, BTN);
    let import_h = if touch { TOUCH_IMPORT_H } else { IMPORT_H };
    let undo_space = if has_undo { UNDO_H + GAP } else { 0.0 };
    let import_y = body.bottom() - GAP - undo_space - import_h;
    let vp_y = header.bottom() + GAP;
    let viewport = Rect::new(
        body.x + 4.0,
        vp_y,
        (body.w - 8.0).max(0.0),
        (import_y - GAP - vp_y).max(24.0),
    );
    let import_btn = Rect::new(
        body.x + 4.0,
        import_y.max(vp_y + 24.0),
        viewport.w,
        import_h,
    );
    let undo_bar = has_undo.then(|| {
        let bar = Rect::new(
            body.x + 4.0,
            body.bottom() - GAP - UNDO_H,
            viewport.w,
            UNDO_H,
        );
        let bw = 46.0_f32.min((bar.w * 0.42).floor()).max(32.0);
        (
            bar,
            Rect::new(bar.right() - bw - 3.0, bar.y + 4.0, bw, bar.h - 8.0),
        )
    });
    let content_h: f32 = store
        .groups
        .iter()
        .map(|g| {
            GROUP_H
                + GAP
                + if g.collapsed {
                    0.0
                } else {
                    g.entries.len() as f32 * (ENTRY_H + 2.0)
                }
        })
        .sum();
    let max_scroll = (content_h - viewport.h).max(0.0);
    let wide = viewport.w >= COMPACT_W;
    let mut y = viewport.y - scroll.clamp(0.0, max_scroll);
    let mut groups = Vec::with_capacity(store.groups.len());

    for (gi, g) in store.groups.iter().enumerate() {
        let g_top = y;
        let row_x = viewport.x + STRIP_W + 2.0;
        let row_w = (viewport.w - STRIP_W - 2.0).max(0.0);
        let g_header = Rect::new(row_x, y, row_w, GROUP_H);
        let del_btn = Rect::new(g_header.right() - BTN - 2.0, g_header.y + 4.0, BTN, BTN);
        let export_btn = Rect::new(del_btn.x - BTN - 2.0, g_header.y + 4.0, BTN, BTN);
        let mode_btn = Rect::new(export_btn.x - BTN - 2.0, g_header.y + 4.0, BTN, BTN);
        let (pin_btn, chain_btn, left_anchor) = if g.mode == GroupMode::ChainMode {
            let pin = Rect::new(mode_btn.x - BTN - 2.0, g_header.y + 4.0, BTN, BTN);
            let chain = Rect::new(pin.x - BTN - 2.0, g_header.y + 4.0, BTN, BTN);
            (Some(pin), Some(chain), chain.x)
        } else {
            (None, None, mode_btn.x)
        };
        let (dec_btn, count_rect, inc_btn) = if wide && left_anchor - g_header.x >= 96.0 {
            let inc = Rect::new(left_anchor - 16.0, g_header.y + 5.0, 14.0, 16.0);
            let cnt = Rect::new(inc.x - 24.0, g_header.y + 5.0, 24.0, 16.0);
            let dec = Rect::new(cnt.x - 14.0, g_header.y + 5.0, 14.0, 16.0);
            (Some(dec), Some(cnt), Some(inc))
        } else {
            (
                None,
                Some(Rect::new(left_anchor - 24.0, g_header.y + 5.0, 22.0, 16.0)),
                None,
            )
        };
        y += GROUP_H + 2.0;

        let mut entries = Vec::new();
        if !g.collapsed {
            let icon_s = if wide { 22.0 } else { 20.0 };
            let cnt_w = if wide { 26.0 } else { 20.0 };
            for (ei, entry) in g.entries.iter().enumerate() {
                let row = Rect::new(row_x, y, row_w, ENTRY_H);
                let icon = Rect::new(
                    row.x + 3.0,
                    row.y + (ENTRY_H - icon_s) * 0.5,
                    icon_s,
                    icon_s,
                );
                let inc = Rect::new(row.right() - 17.0, row.y + 7.5, 15.0, 15.0);
                let count_rect = Rect::new(inc.x - cnt_w, inc.y, cnt_w, 15.0);
                let dec = Rect::new(count_rect.x - 15.0, inc.y, 15.0, 15.0);
                let craft_btn = matches!(entry, BookmarkEntry::SavedRecipe { .. })
                    .then(|| Rect::new(dec.x - 17.0, inc.y, 15.0, 15.0));
                entries.push(EntryLayout {
                    entry_idx: ei,
                    row,
                    icon,
                    craft_btn,
                    dec_btn: dec,
                    count_rect,
                    inc_btn: inc,
                });
                y += ENTRY_H + 2.0;
            }
        }
        let strip = Rect::new(viewport.x, g_top, STRIP_W, (y - g_top - 2.0).max(GROUP_H));
        y += 2.0;
        groups.push(GroupLayout {
            group_idx: gi,
            group_id: g.id.clone(),
            strip,
            header: g_header,
            chain_btn,
            pin_btn,
            mode_btn,
            export_btn,
            dec_btn,
            count_rect,
            inc_btn,
            del_btn,
            entries,
        });
    }
    RailLayout {
        body,
        header,
        new_group_btn,
        close_btn,
        viewport,
        max_scroll,
        groups,
        import_btn,
        undo_bar,
    }
}

pub(crate) fn hit_test(lay: &RailLayout, at: (f32, f32)) -> Option<RailHit> {
    let on = |r: Rect| r.contains(at.0, at.1);
    if lay.undo_bar.is_some_and(|(_, btn)| on(btn)) {
        return Some(RailHit::UndoDelete);
    }
    if on(lay.import_btn) {
        return Some(RailHit::ImportPreset);
    }
    if lay.close_btn.is_some_and(on) {
        return Some(RailHit::CloseDrawer);
    }
    if on(lay.new_group_btn) {
        return Some(RailHit::NewGroup);
    }
    if !on(lay.viewport) {
        return None;
    }
    for g in &lay.groups {
        if on(g.del_btn) {
            return Some(RailHit::GroupDelete(g.group_id.clone()));
        }
        if on(g.export_btn) {
            return Some(RailHit::GroupExport(g.group_id.clone()));
        }
        if on(g.mode_btn) {
            return Some(RailHit::GroupMode(g.group_id.clone()));
        }
        if g.pin_btn.is_some_and(on) {
            return Some(RailHit::GroupPinHud(g.group_id.clone()));
        }
        if g.chain_btn.is_some_and(on) {
            return Some(RailHit::GroupChainCraft(g.group_id.clone()));
        }
        if g.dec_btn.is_some_and(on) {
            return Some(RailHit::GroupDec(g.group_id.clone()));
        }
        if g.inc_btn.is_some_and(on) {
            return Some(RailHit::GroupInc(g.group_id.clone()));
        }
        if g.count_rect.is_some_and(on) {
            return Some(RailHit::GroupCount(g.group_id.clone()));
        }
        if on(g.strip) {
            return Some(RailHit::GroupStrip(g.group_id.clone()));
        }
        if on(g.header) {
            return Some(RailHit::GroupToggle(g.group_id.clone()));
        }
        for e in &g.entries {
            if e.craft_btn.is_some_and(on) {
                return Some(RailHit::EntryCraft(g.group_id.clone(), e.entry_idx));
            }
            if on(e.dec_btn) {
                return Some(RailHit::EntryDec(g.group_id.clone(), e.entry_idx));
            }
            if on(e.inc_btn) {
                return Some(RailHit::EntryInc(g.group_id.clone(), e.entry_idx));
            }
            if on(e.count_rect) {
                return Some(RailHit::EntryCount(g.group_id.clone(), e.entry_idx));
            }
            if on(e.row) {
                return Some(RailHit::EntryRow(g.group_id.clone(), e.entry_idx));
            }
        }
    }
    None
}
