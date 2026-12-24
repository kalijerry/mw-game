//! 路标界面帧末动作执行：解析待打开的 B 键新建请求，执行新建、改名、显隐、换色、批量编辑与定位。

use super::{WpAct, WpDraft, WpOutcome, WpPanel, WpPending};
use crate::overlay::hud::HudInfo;
use crate::overlay::map_draw::{full_rect, PIXEL};
use crate::overlay::Overlay;
use mw_map::Viewport;
use mw_ui::i18n::{tr, tr_args};
use mw_world::{coord, Coord};
use std::collections::BTreeSet;

impl Overlay {
    /// 帧末：先解析待打开的新建弹窗，再执行界面积累的动作。
    pub fn apply_wp_ui(&mut self, screen: (f32, f32), info: &HudInfo) -> WpOutcome {
        if let Some(pending) = self.wp_ui.pending.take() {
            let pos = match pending {
                WpPending::CreateAtPlayer => [
                    info.pos.x.floor() as Coord,
                    info.pos.y.floor() as Coord,
                    info.pos.z.floor() as Coord,
                ],
                WpPending::CreateAtMapCenter => {
                    let (_, _, w, h) = full_rect(screen);
                    let cx = info.pos.x + self.map.pan.0;
                    let cz = info.pos.z + self.map.pan.1;
                    let size = ((w / PIXEL) as u32, (h / PIXEL) as u32);
                    let view = Viewport::new((cx, cz), self.map.scale, size);
                    let (wx, wz) = view.to_world(size.0 as f32 / 2.0, size.1 as f32 / 2.0);
                    let (x, z) = (wx.floor() as Coord, wz.floor() as Coord);
                    let y = self
                        .cache
                        .get(x, z)
                        .map_or(info.pos.y.floor() as Coord, |c| coord(c.height + 1));
                    [x, y, z]
                }
            };
            let dim = self.waypoints.dim().to_owned();
            let back = matches!(self.wp_ui.view.get_mut().panel, WpPanel::List);
            self.open_waypoint_create_at(pos, dim, back);
        }
        let mut out = WpOutcome {
            note: self.wp_ui.pending_note.borrow_mut().take(),
        };
        if let Some(filter) = self.wp_ui.pending_group_filter.borrow_mut().take() {
            self.map.group_filter = filter;
        }
        let acts = std::mem::take(self.wp_ui.acts.get_mut());
        for act in acts {
            self.exec_wp_act(act, info, &mut out);
        }
        let existing: BTreeSet<(String, String)> = self
            .waypoints
            .all_marks()
            .into_iter()
            .map(|d| (d.dim, d.mark.name))
            .collect();
        self.wp_ui
            .view
            .get_mut()
            .picked
            .retain(|k| existing.contains(k));
        out
    }

    fn exec_wp_act(&mut self, act: WpAct, info: &HudInfo, out: &mut WpOutcome) {
        match act {
            WpAct::CancelCreate => {
                let _ = self.wp_ui_back();
            }
            WpAct::Close => {
                self.close_wp_ui();
            }
            WpAct::OpenCreate => {
                self.wp_ui.pending = Some(if self.map.open {
                    WpPending::CreateAtMapCenter
                } else {
                    WpPending::CreateAtPlayer
                });
            }
            WpAct::Create(draft) => self.exec_wp_create(draft, out),
            WpAct::ToggleEnable { dim, name, on } => {
                out.note = self.waypoints.set_enabled_in(&dim, &name, on).err();
            }
            WpAct::ToggleGlobal { dim, name, global } => {
                out.note = self.waypoints.set_global_in(&dim, &name, global).err();
            }
            WpAct::SetColor { dim, name, color } => {
                out.note = self.waypoints.set_color_in(&dim, &name, color).err();
                self.wp_ui.view.get_mut().color_row = None;
            }
            WpAct::Rename { dim, old, new } => match self.waypoints.rename_in(&dim, &old, &new) {
                Ok(()) => {
                    let v = self.wp_ui.view.get_mut();
                    if v.picked.remove(&(dim.clone(), old)) {
                        v.picked.insert((dim, new.trim().to_owned()));
                    }
                    v.editing = None;
                }
                Err(e) => out.note = Some(e),
            },
            WpAct::Delete(items) => {
                let n = items
                    .iter()
                    .filter(|(d, name)| self.waypoints.remove_in(d, name))
                    .count();
                let v = self.wp_ui.view.get_mut();
                for key in &items {
                    v.picked.remove(key);
                }
                out.note = Some(tr_args("desk.map.deleted", &[("n", &n.to_string())]));
            }
            WpAct::BatchEnable(items, on) => {
                let n = items
                    .iter()
                    .filter(|(d, name)| self.waypoints.set_enabled_in(d, name, on).is_ok())
                    .count();
                let key = if on {
                    "desk.wp.batch_shown"
                } else {
                    "desk.wp.batch_hidden"
                };
                out.note = Some(tr_args(key, &[("n", &n.to_string())]));
            }
            WpAct::BatchGlobal(items, global) => {
                let n = items
                    .iter()
                    .filter(|(d, name)| self.waypoints.set_global_in(d, name, global).is_ok())
                    .count();
                let key = if global {
                    "desk.wp.batch_scoped_global"
                } else {
                    "desk.wp.batch_scoped_local"
                };
                out.note = Some(tr_args(key, &[("n", &n.to_string())]));
            }
            WpAct::BatchColor(items, color) => {
                let n = items
                    .iter()
                    .filter(|(d, name)| self.waypoints.set_color_in(d, name, color).is_ok())
                    .count();
                self.wp_ui.view.get_mut().batch_color_open = false;
                out.note = Some(tr_args("desk.wp.batch_colored", &[("n", &n.to_string())]));
            }
            WpAct::SetGroup { dim, name, group } => {
                match crate::overlay::wp_share::normalize_group_input(&group)
                    .and_then(|g| self.waypoints.set_group_in(&dim, &name, &g))
                {
                    Ok(()) => self.wp_ui.view.get_mut().group_editing = None,
                    Err(e) => out.note = Some(e),
                }
            }
            WpAct::BatchGroup(items, group) => {
                match crate::overlay::wp_share::normalize_group_input(&group) {
                    Ok(g) => {
                        let n = items
                            .iter()
                            .filter(|(d, name)| self.waypoints.set_group_in(d, name, &g).is_ok())
                            .count();
                        let v = self.wp_ui.view.get_mut();
                        v.batch_group_open = false;
                        v.batch_group_focused = false;
                        out.note = Some(tr_args("desk.wp.batch_grouped", &[("n", &n.to_string())]));
                    }
                    Err(e) => out.note = Some(e),
                }
            }
            WpAct::RequestShare { dim, name } => {
                out.note = self.request_share_waypoint(&dim, &name);
            }
            WpAct::ConfirmShare { dim, name } => {
                self.wp_ui.view.get_mut().share_confirm = None;
                out.note = match self.send_share_waypoint(&dim, &name) {
                    Ok(msg) | Err(msg) => Some(msg),
                };
            }
            WpAct::CancelShare => {
                self.wp_ui.view.get_mut().share_confirm = None;
            }
            WpAct::AcceptShared(idx) => {
                out.note = match self.accept_shared_waypoint(idx) {
                    Ok(msg) | Err(msg) => Some(msg),
                };
            }
            WpAct::DismissShared(idx) => {
                self.dismiss_shared_waypoint(idx);
            }
            WpAct::Focus { dim, pos } => {
                if dim == self.waypoints.dim() {
                    self.close_wp_ui();
                    self.map.open = true;
                    self.map
                        .focus_world((info.pos.x, info.pos.z), (pos[0] as f64, pos[2] as f64));
                } else {
                    out.note = Some(tr("desk.wp.err_other_dim"));
                }
            }
        }
    }

    fn exec_wp_create(&mut self, mut draft: WpDraft, out: &mut WpOutcome) {
        let name = draft.name.trim().to_owned();
        if name.is_empty() {
            draft.error = Some(tr("desk.wp.err_empty"));
            self.wp_ui.view.get_mut().panel = WpPanel::Create(draft);
            return;
        }
        let group = match crate::overlay::wp_share::normalize_group_input(&draft.group) {
            Ok(g) => g,
            Err(e) => {
                draft.error = Some(e);
                self.wp_ui.view.get_mut().panel = WpPanel::Create(draft);
                return;
            }
        };
        match self
            .waypoints
            .add_with(&draft.dim, &name, draft.pos, draft.color, draft.enabled)
            .and_then(|()| {
                if !draft.global {
                    self.waypoints.set_global_in(&draft.dim, &name, false)
                } else {
                    Ok(())
                }
            })
            .and_then(|()| {
                if !group.is_empty() {
                    self.waypoints.set_group_in(&draft.dim, &name, &group)
                } else {
                    Ok(())
                }
            }) {
            Ok(()) => {
                let [x, y, z] = draft.pos;
                out.note = Some(tr_args(
                    "desk.map.added",
                    &[
                        ("name", &name),
                        ("x", &x.to_string()),
                        ("y", &y.to_string()),
                        ("z", &z.to_string()),
                    ],
                ));
                let v = self.wp_ui.view.get_mut();
                if v.return_to_list {
                    v.panel = WpPanel::List;
                    v.return_to_list = false;
                } else {
                    self.close_wp_ui();
                }
            }
            Err(e) => {
                draft.error = Some(e);
                self.wp_ui.view.get_mut().panel = WpPanel::Create(draft);
            }
        }
    }
}
