//! 画面设置。所有主题入口在同一处登记，按分页筛选。切换分页保留同一份撤销基准。
use super::picture::{Pic, Sub};
use super::tabs::Cell;
use crate::settings::Field;

/// 由「影视」枢纽与各主题子单登记的额外子页入口（按名称排序插入）。
#[allow(dead_code)]
pub(super) const EXTRA_SUBS: &[Sub] = &[
    // 主题子页入口按名称排序插在此处。
    Sub::Camera,
    Sub::Cinema,
    Sub::Clouds,
    Sub::Gi,
    Sub::Grade,
    Sub::Look,
    Sub::Materials,
    Sub::Optics,
    Sub::Sky,
    Sub::Tape,
    Sub::Water,
];

/// 「影视」子页的控件列表。玩家可在此一键切到第六档「影视」、打开高级画质或镜头页，
/// 并支持应用、撤销与返回，不干扰最低到最高五档默认画面。
pub(super) const CINEMA_CELLS: &[Cell] = &[
    Cell::Field(Field::Shaders),
    Cell::Pic(Pic::Tabs),
    Cell::Pic(Pic::Back),
    Cell::Pic(Pic::Apply),
    Cell::Pic(Pic::Undo),
    Cell::Pic(Pic::Open(Sub::Quality)),
    Cell::Pic(Pic::Open(Sub::Lens)),
    // 新画质主题按名称插入，自动显示在第一页。
    Cell::Pic(Pic::Open(Sub::Camera)),
    Cell::Pic(Pic::Open(Sub::Clouds)),
    Cell::Pic(Pic::Open(Sub::Gi)),
    Cell::Pic(Pic::Open(Sub::Grade)),
    Cell::Pic(Pic::Open(Sub::Look)),
    Cell::Pic(Pic::Open(Sub::Materials)),
    Cell::Pic(Pic::Open(Sub::Optics)),
    Cell::Pic(Pic::Open(Sub::Sky)),
    Cell::Pic(Pic::Open(Sub::Tape)),
    Cell::Pic(Pic::Open(Sub::Water)),
];

/// 插在「影视」子页或扩展控件前面的分区标题键（勿匹配主画面页已有的入口，避免影响主画面页分节）。
pub(super) const fn header(pic: Pic) -> Option<&'static str> {
    let _ = pic;
    None
}

/// 「影视」子页与扩展入口在语言表里的控件名；不是这里管的返回 `None`。
pub(super) const fn name(pic: Pic) -> Option<&'static str> {
    match pic {
        Pic::Open(Sub::Camera) => Some("open_camera"),
        Pic::Open(Sub::Cinema) => Some("open_cinema"),
        Pic::Open(Sub::Clouds) => Some("open_clouds"),
        Pic::Open(Sub::Gi) => Some("open_gi"),
        Pic::Open(Sub::Grade) => Some("open_grade"),
        Pic::Open(Sub::Look) => Some("open_look"),
        Pic::Open(Sub::Materials) => Some("open_materials"),
        Pic::Open(Sub::Optics) => Some("open_optics"),
        Pic::Open(Sub::Sky) => Some("open_sky"),
        Pic::Open(Sub::Tape) => Some("open_tape"),
        Pic::Open(Sub::Water) => Some("open_water"),
        _ => None,
    }
}

pub(super) const PAGES: &[&str] = &[
    "picture.page.quality",
    "picture.page.camera",
    "picture.page.look",
    "picture.page.tape",
];

pub(super) fn visible(cell: Cell, section: usize) -> bool {
    let page = match cell {
        Cell::Pic(Pic::Open(Sub::Camera | Sub::Lens | Sub::Optics)) => 1,
        Cell::Pic(Pic::Open(Sub::Grade | Sub::Look)) => 2,
        Cell::Pic(Pic::Open(Sub::Tape)) => 3,
        Cell::Pic(Pic::Open(_)) => 0,
        _ => return true,
    };
    page == section
}
