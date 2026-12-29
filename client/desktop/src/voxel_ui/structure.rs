//! 未成形多方块控制器的搭建清单：缺什么、各几个、缺在哪一层哪一格。

use super::site::{OpenSite, ONE_CLICK, WITH_HALL};
use super::{title, VoxelUi};
use mw_play::{CellState, PlanSheet, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::machine::Tone;
use mw_ui::site_diagram::{Layer, Mark};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord};
use std::collections::BTreeMap;

fn block_name(game: &VoxelGame, block: BlockId) -> String {
    if let Some(item) = game.bindings().item_of(block) {
        return mw_ui::i18n::item_def_name(game.items().get(item));
    }
    game.registry()
        .def(block)
        .map_or_else(String::new, |d| d.name.clone())
}

/// 巨构清单最多列几种方块。
const HUGE_ROWS: usize = 40;

/// 按高度分层；各层用同一个水平范围，上下对得齐。
pub(super) fn layers(cells: &[(BlockPos, CellState)], controller: BlockPos) -> Vec<Layer> {
    let xs = cells.iter().map(|c| c.0.x);
    let zs = cells.iter().map(|c| c.0.z);
    let (Some(x0), Some(x1)) = (xs.clone().min(), xs.max()) else {
        return Vec::new();
    };
    let (Some(z0), Some(z1)) = (zs.clone().min(), zs.max()) else {
        return Vec::new();
    };
    let mut by_y: BTreeMap<Coord, Vec<(u32, u32, Mark)>> = BTreeMap::new();
    for &(pos, state) in cells {
        let mark = match state {
            _ if pos == controller => Mark::Controller,
            CellState::Present => Mark::Present,
            CellState::Wrong => Mark::Wrong,
            CellState::Missing => Mark::Missing,
        };
        let at = ((pos.x - x0) as u32, (pos.z - z0) as u32, mark);
        by_y.entry(pos.y).or_default().push(at);
    }
    by_y.into_values()
        .enumerate()
        .map(|(i, cells)| Layer {
            label: tr_args("desk.vui.structure.layer", &[("n", &(i + 1).to_string())]),
            width: (x1 - x0 + 1) as u32,
            depth: (z1 - z0 + 1) as u32,
            cells,
        })
        .collect()
}

/// 搭建清单底部按钮的文字键：创造模式一键搭建，生存模式派飞行机搭建。单机和联机共用。
pub(super) fn plan_button(creative: bool) -> &'static str {
    if creative {
        "desk.vui.structure.build"
    } else {
        "desk.vui.structure.haul"
    }
}

impl VoxelUi {
    /// 那里是未成形的控制器时开搭建清单。
    pub(super) fn open_structure(&mut self, game: &VoxelGame, pos: BlockPos) -> bool {
        let Some(plan) = game.structure_plan(pos) else {
            return false;
        };
        let creative = self.ui.with_survival(|s| s.mode) == mw_play::Mode::Creative;
        let button = plan_button(creative);
        let sheet = PlanSheet::new(&plan);
        let drawing = layers(&sheet.cells, pos);
        self.show_plan(game, pos, &sheet, drawing, button);
        true
    }

    /// 画一份搭建清单，单机和联机共用。`drawing` 是清单下面的俯视图，巨构不画就给空的。
    pub(super) fn show_plan(
        &mut self,
        game: &VoxelGame,
        pos: BlockPos,
        sheet: &PlanSheet,
        drawing: Vec<Layer>,
        button: &str,
    ) {
        let mut need: BTreeMap<String, (Option<mw_items::ItemId>, [u8; 3], u32)> = BTreeMap::new();
        for &(block, n) in &sheet.need {
            let item = game.bindings().item_of(block);
            let color = item.map_or([120, 140, 160], |i| {
                let c = game.items().get(i).color;
                [
                    ((c >> 16) & 0xff) as u8,
                    ((c >> 8) & 0xff) as u8,
                    (c & 0xff) as u8,
                ]
            });
            let entry = need
                .entry(block_name(game, block))
                .or_insert((item, color, 0));
            entry.2 += n;
        }
        let total: u32 = need.values().map(|e| e.2).sum();
        let mut rows = vec![tr_args(
            "desk.vui.structure.missing",
            &[("n", &total.to_string())],
        )];
        let mut tones = vec![Tone::Blocked];
        let huge = sheet.cells.is_empty();
        let mut need: Vec<(String, Option<mw_items::ItemId>, [u8; 3], u32)> = need
            .into_iter()
            .map(|(name, (item, color, n))| (name, item, color, n))
            .collect();
        if huge {
            need.sort_by(|a, b| b.3.cmp(&a.3));
            need.truncate(HUGE_ROWS);
        }
        let bp_items = need
            .iter()
            .map(|(name, item, color, n)| mw_ui::site_screen::BlueprintItem {
                item: *item,
                color: *color,
                name: name.clone(),
                needed: *n,
            })
            .collect();
        for (name, _, _, n) in &need {
            let n = n.to_string();
            let args = [("item", name.as_str()), ("n", n.as_str())];
            rows.push(tr_args("desk.vui.structure.need", &args));
            tones.push(Tone::Quiet);
        }
        if sheet.wrong > 0 {
            let n = sheet.wrong.to_string();
            rows.push(tr_args("desk.vui.structure.wrong", &[("n", &n)]));
            tones.push(Tone::Waiting);
        }
        if !drawing.is_empty() {
            rows.push(tr("desk.vui.structure.legend"));
            tones.push(Tone::Quiet);
        }
        let name = title(game, pos);
        let hall = game.has_hall(pos);
        let mut buttons = vec![tr(button)];
        if hall {
            rows.push(tr("desk.vui.structure.hall_note"));
            tones.push(Tone::Quiet);
            buttons.push(tr("desk.vui.structure.hall"));
        }
        let keys = [ONE_CLICK].into_iter().chain(hall.then_some(WITH_HALL));
        self.site_at = Some(OpenSite::buttons(pos, keys.map(Into::into)));
        self.ui.ui.open_site(name, rows, buttons);
        self.ui.ui.mark_site_rows(tones);
        let single_layer = !drawing.is_empty();
        let mut notes = Vec::new();
        for &(p, state) in sheet
            .cells
            .iter()
            .filter(|(_, s)| *s != CellState::Present)
            .take(16)
        {
            let key = match state {
                CellState::Wrong => "desk.vui.structure.issue_wrong",
                _ => "desk.vui.structure.issue_missing",
            };
            let [x, y, z] = [p.x, p.y, p.z].map(|v| v.to_string());
            let tone = if state == CellState::Wrong {
                Tone::Waiting
            } else {
                Tone::Blocked
            };
            notes.push((tr_args(key, &[("x", &x), ("y", &y), ("z", &z)]), tone));
        }
        self.ui.ui.set_site_view(mw_ui::SiteView::Blueprint(
            mw_ui::site_screen::BlueprintView {
                layers: drawing,
                items: bp_items,
                total_missing: total,
                wrong_count: sheet.wrong,
                single_layer,
                selected_layer: 0,
                gap_look_idx: None,
                gap_toggle_idx: None,
                gap_hidden: false,
                primary_action_idx: Some(0),
                hall_action_idx: hall.then_some(1),
                legend: super::site_view::default_legend(),
                notes,
            },
        ));
        self.ui.notify(mw_ui::UiAction::Opened);
    }

    /// 搭建清单上的按钮：搭设备，或连厂房一起搭。返回给玩家看的提示。
    pub(super) fn press_build(
        &mut self,
        game: &mut VoxelGame,
        pos: BlockPos,
        hall: bool,
    ) -> Option<String> {
        let at = [pos.x, pos.y, pos.z];
        let order = if hall {
            mw_crew::Order::BuildHall
        } else {
            mw_crew::Order::Build
        };
        // 联机由服务端核对权限和材料，结果从公告里来。
        if game.request_crew(at, order) {
            return None;
        }
        let creative = self.ui.with_survival(|s| s.mode) == mw_play::Mode::Creative;
        let depot = game.find_depot(at).filter(|_| !creative);
        if depot.is_none() && !creative {
            return Some(tr("desk.vui.structure.no_depot"));
        }
        let count = match (hall, depot) {
            (true, depot) => game.megabuild_hall(pos, depot),
            (false, Some(depot)) => game.megabuild_haul(pos, depot),
            (false, None) => game.megabuild_start(pos),
        };
        if hall && count == 0 {
            return Some(tr("desk.vui.structure.hall_done"));
        }
        let count = count.to_string();
        Some(tr_args("desk.vui.structure.building", &[("n", &count)]))
    }
}

#[cfg(test)]
mod button_tests {
    use super::plan_button;

    #[test]
    fn plan_button_follows_the_mode() {
        assert_eq!(plan_button(true), "desk.vui.structure.build");
        assert_eq!(plan_button(false), "desk.vui.structure.haul");
    }
}
