//! 全屏地图的右键菜单：打开在哪、现在看哪一页、按下的项怎么执行。画法在 `map_menu_draw`。

use super::hud::HudInfo;
use super::map_draw::{full_rect, PIXEL};
use super::Overlay;
use egui::{Pos2, Rect};
use mw_map::Viewport;
use mw_ui::i18n::tr_args;
use mw_world::{coord, Coord};
use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;

/// 右键点中的那一处。
#[derive(Clone, Copy, Debug)]
pub(super) struct Spot {
    pub x: Coord,
    pub z: Coord,
    /// 地表上可站的高度；还没探明为空。
    pub ground: Option<Coord>,
    /// 新建路标用的高度：没探明时取玩家高度。
    pub y: Coord,
}

/// 菜单的一页。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Page {
    /// 空地。
    Ground,
    /// 一个路标。
    Point(String),
    /// 路标列表；`near` 为空是全部，否则只列点击处挤在一起的那几个。
    List {
        near: Option<Vec<String>>,
        picked: BTreeSet<String>,
    },
    Rename {
        name: String,
        text: String,
    },
    Color(String),
}

/// 菜单里按下的项。
#[derive(Clone, Debug)]
pub(super) enum Act {
    Show(Page),
    Create,
    /// 传到这个脚下位置。
    Teleport([f64; 3]),
    Copy([Coord; 3]),
    Rename(String, String),
    Color(String, u8),
    Enable(String, bool),
    Global(String, bool),
    Delete(Vec<String>),
}

#[derive(Clone, Debug)]
pub(super) struct Menu {
    pub at: Pos2,
    pub spot: Spot,
    pub page: Page,
}

/// 菜单状态。绘制只拿到 `&Overlay`，所以按下的项先记下，帧末执行。
#[derive(Default)]
pub struct MenuState {
    pub(super) open: RefCell<Option<Menu>>,
    pub(super) acts: RefCell<Vec<Act>>,
    /// 上一帧菜单占的地方，点在里面不算点地图。
    pub(super) rect: Cell<Option<Rect>>,
    /// 现在能不能传送（服务端照样核对）。
    pub may_teleport: bool,
}

/// 一帧里菜单要窗口层做的事。
#[derive(Debug, Default)]
pub struct MenuOutcome {
    /// 传到这个脚下位置。
    pub teleport: Option<[f64; 3]>,
    /// 给玩家看的提示。
    pub note: Option<String>,
}

/// 一格正中的脚下位置。
pub(super) fn feet(at: [Coord; 3]) -> [f64; 3] {
    [at[0] as f64 + 0.5, at[1] as f64, at[2] as f64 + 0.5]
}

impl Overlay {
    /// 屏幕点 `at` 是否落在大地图的菜单、工具条、领地抽屉或路标面板上。
    pub fn map_ui_at(&self, at: (f32, f32), size: (u32, u32), scale: f64) -> bool {
        let k = scale as f32;
        let screen = (size.0 as f32 / k, size.1 as f32 / k);
        self.wp_ui.is_open() || self.map_covered(at) || self.point_in_map_ui(at, screen)
    }

    /// 屏幕点 `at` 是否落在菜单上。
    pub fn map_covered(&self, at: (f32, f32)) -> bool {
        let p = Pos2::new(at.0, at.1);
        self.map_menu.rect.get().is_some_and(|r| r.contains(p))
    }

    /// 菜单开着就关掉，返回是否关了。
    pub fn close_map_menu(&mut self) -> bool {
        self.map_menu.rect.set(None);
        self.map_menu.acts.get_mut().clear();
        self.map_menu.open.get_mut().take().is_some()
    }

    /// 正在菜单里改名字：按键归输入框。
    pub fn map_menu_typing(&self) -> bool {
        matches!(
            self.map_menu.open.borrow().as_ref().map(|m| &m.page),
            Some(Page::Rename { .. })
        )
    }

    /// Esc：改名、换色退回上一页，其余关菜单。返回是否用掉了。
    pub(super) fn map_menu_back(&mut self) -> bool {
        if let Some(m) = self.map_menu.open.get_mut() {
            if let Page::Rename { name, .. } | Page::Color(name) = &m.page {
                m.page = Page::Point(name.clone());
                return true;
            }
        }
        self.close_map_menu()
    }

    /// 右键点地图：按指着的东西打开菜单。不在地图上只关掉原来的。
    pub fn open_map_menu(&mut self, screen: (f32, f32), info: &HudInfo) {
        self.close_map_menu();
        let Some((wx, wz)) = self.hover_world(screen.0, screen.1, info) else {
            return;
        };
        let Some((mx, my)) = self.map.hover else {
            return;
        };
        let (x, z) = (wx.floor() as Coord, wz.floor() as Coord);
        let ground = self.cache.get(x, z).map(|c| coord(c.height + 1));
        let spot = Spot {
            x,
            z,
            ground,
            y: ground.unwrap_or(info.pos.y.floor() as Coord),
        };
        let (left, top, w, h) = full_rect(screen);
        let rect = Rect::from_min_size(Pos2::new(left, top), egui::vec2(w, h));
        let center = (info.pos.x + self.map.pan.0, info.pos.z + self.map.pan.1);
        let size = ((w / PIXEL) as u32, (h / PIXEL) as u32);
        let view = Viewport::new(center, self.map.scale, size);
        let at = Pos2::new(mx, my);
        let mut near = self.marks_near(at, &view, rect, (info.pos.x, info.pos.z));
        let page = match near.len() {
            0 => Page::Ground,
            1 => Page::Point(near.remove(0)),
            _ => Page::List {
                near: Some(near),
                picked: BTreeSet::new(),
            },
        };
        *self.map_menu.open.get_mut() = Some(Menu { at, spot, page });
    }

    /// 从右侧工具条打开某个路标的菜单。
    pub(super) fn open_point_menu(&mut self, name: String, at: Pos2) {
        self.close_map_menu();
        let Some(m) = self.waypoints.marks().into_iter().find(|m| m.name == name) else {
            return;
        };
        let [x, y, z] = m.pos;
        let spot = Spot {
            x,
            z,
            ground: Some(y),
            y,
        };
        let page = Page::Point(name);
        *self.map_menu.open.get_mut() = Some(Menu { at, spot, page });
    }

    fn free_name(&self) -> String {
        let taken: BTreeSet<String> = self.waypoints.marks().into_iter().map(|m| m.name).collect();
        (1..)
            .map(|n| format!("路标{n}"))
            .find(|n| !taken.contains(n))
            .unwrap_or_default()
    }

    /// 在点中处新建路标，返回提示。
    fn create_at(&mut self, spot: Spot) -> String {
        let name = self.free_name();
        if let Err(e) = self.waypoints.add(&name, [spot.x, spot.y, spot.z]) {
            return e;
        }
        tr_args(
            "desk.map.added",
            &[
                ("name", &name),
                ("x", &mw_ui::privacy::mask_axis(self.privacy, spot.x)),
                ("y", &mw_ui::privacy::mask_axis(self.privacy, spot.y)),
                ("z", &mw_ui::privacy::mask_axis(self.privacy, spot.z)),
            ],
        )
    }

    /// 执行本帧在菜单里按下的项。
    pub fn apply_map_menu(&mut self) -> MenuOutcome {
        let mut out = MenuOutcome::default();
        if !self.map.open {
            self.close_map_menu();
            return out;
        }
        let acts = std::mem::take(self.map_menu.acts.get_mut());
        for act in acts {
            let Some(menu) = self.map_menu.open.get_mut().clone() else {
                break;
            };
            let mut next = None;
            match act {
                Act::Show(page) => next = Some(page),
                Act::Create => out.note = Some(self.create_at(menu.spot)),
                Act::Teleport(at) => out.teleport = Some(at),
                Act::Copy([x, y, z]) => {
                    let text = format!("{x} {y} {z}");
                    let shown = mw_ui::privacy::mask_xyz_space(self.privacy, x, y, z);
                    out.note = Some(tr_args("desk.map.copied", &[("at", &shown)]));
                    self.clipboard = Some(text);
                }
                Act::Rename(old, new) => match self.waypoints.rename(&old, &new) {
                    Ok(()) => {}
                    Err(e) => {
                        out.note = Some(e);
                        next = Some(menu.page.clone());
                    }
                },
                Act::Color(name, color) => {
                    out.note = self.waypoints.set_color(&name, color).err();
                }
                Act::Enable(name, on) => {
                    out.note = self.waypoints.set_enabled(&name, on).err();
                }
                Act::Global(name, global) => {
                    out.note = self.waypoints.set_global(&name, global).err();
                }
                Act::Delete(names) => {
                    let n = names.iter().filter(|n| self.waypoints.remove(n)).count();
                    out.note = Some(tr_args("desk.map.deleted", &[("n", &n.to_string())]));
                }
            }
            match next {
                Some(page) => {
                    if let Some(m) = self.map_menu.open.get_mut() {
                        m.page = page;
                    }
                }
                None => {
                    self.close_map_menu();
                }
            }
        }
        if out.teleport.is_some() {
            self.map.open = false;
            self.close_map_menu();
        }
        out
    }

    /// 空地菜单里“传送到这里”的落点：没探明的地方为空。
    pub(super) fn ground_feet(spot: Spot) -> Option<[f64; 3]> {
        spot.ground.map(|y| feet([spot.x, y, spot.z]))
    }
}
