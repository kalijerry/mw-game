//! 厂房自检定位：转头去看缺口或敞开的门，开关世界里的描边。只改本机画面。

use super::VoxelUi;
use glam::Vec3;
use mw_play::{SiteAction, SitePage, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_world::BlockPos;

/// 去看最近的缺口。
const LOOK: &str = "gap_look";
/// 收起描边。
const HIDE: &str = "gap_hide";
/// 重新描边。
const SHOW: &str = "gap_show";
/// 眼睛离脚多高。
const EYE: f64 = 1.62;

/// 厂房自检的定位目标。外壳有缺口时先定位缺口；成形后可查影响洁净度的门。
#[derive(Clone, Default)]
pub(super) struct InspectionTargets {
    pub(super) cells: Vec<BlockPos>,
    pub(super) open_doors: bool,
}

impl InspectionTargets {
    pub(super) fn from_page(page: &SitePage) -> Self {
        let cells: Vec<_> = page
            .rows
            .iter()
            .filter_map(|(k, v)| mw_play::gap_cell(k, v))
            .collect();
        if !cells.is_empty() || page.kind != "plant" {
            return Self {
                cells,
                open_doors: false,
            };
        }
        let cells: Vec<_> = page
            .rows
            .iter()
            .filter_map(|(k, v)| mw_play::open_door_cell(k, v))
            .collect();
        Self {
            open_doors: !cells.is_empty(),
            cells,
        }
    }
}

/// 有自检定位目标时显示的按钮；`hidden` 是描边此刻收着。
pub(super) fn buttons(cells: &[BlockPos], hidden: bool) -> Vec<SiteAction> {
    let keys = [LOOK, if hidden { SHOW } else { HIDE }];
    let keys = keys.into_iter().filter(|_| !cells.is_empty());
    keys.map(|key| SiteAction {
        key: key.into(),
        target: "".into(),
        op: "".into(),
        args: "".into(),
    })
    .collect()
}

/// 厂房自检定位按钮的文案。
pub(super) fn label(key: &str, open_doors: bool) -> Option<String> {
    let key = match (key, open_doors) {
        (LOOK, true) => "open_door_look",
        (HIDE, true) => "open_door_hide",
        (SHOW, true) => "open_door_show",
        (LOOK | HIDE | SHOW, false) => key,
        _ => return None,
    };
    Some(tr(&format!("ui.site.act.{key}")))
}

/// 离观察点最近的定位目标，连同偏航、俯仰（弧度）和距离（格，取整）。
fn nearest(cells: &[BlockPos], eye: glam::DVec3) -> Option<(BlockPos, [f32; 2], u32)> {
    let way = |p: &BlockPos| {
        let middle = glam::DVec3::new(p.x as f64, p.y as f64, p.z as f64) + 0.5;
        (middle - eye).as_vec3()
    };
    let near = |a: &&BlockPos, b: &&BlockPos| way(a).length().total_cmp(&way(b).length());
    let p = cells.iter().min_by(near)?;
    let (d, far) = (way(p).normalize_or(Vec3::NEG_Z), way(p).length());
    Some((*p, [d.x.atan2(-d.z), d.y.asin()], far.round() as u32))
}

impl VoxelUi {
    /// 按了自检定位按钮。不是这类按钮返回 `None`，否则返回给玩家看的提示（没有提示为空）。
    pub(super) fn press_gaps(&mut self, game: &mut VoxelGame, key: &str) -> Option<Option<String>> {
        let site = self.site_at.as_mut()?;
        match key {
            HIDE | SHOW => {
                site.hidden = key == HIDE;
                self.ui.ui.close();
                Some(None)
            }
            LOOK => {
                site.hidden = false;
                let eye = game.player().body.pos + glam::DVec3::Y * EYE;
                let (p, [yaw, pitch], far) = nearest(&site.targets.cells, eye)?;
                let look = &mut game.player_mut().look;
                (look.yaw, look.pitch) = (yaw, pitch);
                self.ui.ui.close();
                let at = format!("{} {} {}", p.x, p.y, p.z);
                let words = [("at", at.as_str()), ("n", &far.to_string())];
                let message = if site.targets.open_doors {
                    "ui.site.open_door_seen"
                } else {
                    "ui.site.gap_seen"
                };
                Some(Some(tr_args(message, &words)))
            }
            _ => None,
        }
    }

    /// 要在世界里描边的厂房自检目标；玩家收起描边时为空。
    pub(crate) fn site_gaps(&self) -> &[BlockPos] {
        let site = self.site_at.as_ref().filter(|s| !s.hidden);
        site.map_or(&[], |s| &s.targets.cells)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_nearest_gap_is_faced_squarely() {
        let gaps = [BlockPos::new(30, 5, 0), BlockPos::new(0, 5, 9)];
        let eye = glam::DVec3::new(0.5, 5.5, 0.5);
        let (p, [yaw, pitch], far) = nearest(&gaps, eye).unwrap();
        assert_eq!((p, far), (gaps[1], 9));
        // 正南，平视。
        assert!((yaw.abs() - std::f32::consts::PI).abs() < 1e-5 && pitch.abs() < 1e-5);
        let up = [BlockPos::new(0, 15, 0)];
        assert!((nearest(&up, eye).unwrap().1[1] - std::f32::consts::FRAC_PI_2).abs() < 1e-3);
        assert!(nearest(&[], eye).is_none());
    }

    #[test]
    fn buttons_come_only_with_gaps_and_the_second_one_toggles() {
        let gaps = [BlockPos::new(0, 0, 0)];
        let keys = |hidden| {
            buttons(&gaps, hidden)
                .into_iter()
                .map(|a| a.key.to_string())
        };
        assert_eq!(keys(false).collect::<Vec<_>>(), [LOOK, HIDE]);
        assert_eq!(keys(true).collect::<Vec<_>>(), [LOOK, SHOW]);
        assert!(buttons(&[], false).is_empty());
    }
}
