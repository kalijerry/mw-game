//! 左侧收藏栏行几何与命中区计算，供绘制、事件和悬停提示共用一份坐标。

use mw_items::{BookmarkEntry, BookmarkStore, GroupMode};

use crate::draw::Rect;
mod build_ops;
pub(crate) use build_ops::build;
pub(crate) use build_ops::hit_test;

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
