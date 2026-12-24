//! 地图菜单要的那部分视图：列出当前维度全部路标（含隐藏的），按名字改名、换色、显隐。

use super::{arr, norm, PlayerView};
use mw_items::tools_map_waypoints_later::WpColor;
use mw_runtime::Coord;

/// 一个路标和它在地图上的属性。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// 名称。
    pub name: String,
    /// 方块坐标。
    pub pos: [Coord; 3],
    /// 是否在地图上显示。
    pub enabled: bool,
    /// 颜色编号 0..8，7（白）是默认色。
    pub color: u8,
    /// 是否死亡点。
    pub death: bool,
}

impl PlayerView {
    /// 当前维度的全部路标，含隐藏的，按编号升序。
    pub fn marks(&self) -> Vec<Mark> {
        self.snap
            .entries(self.player, &self.dim)
            .iter()
            .map(|e| Mark {
                name: e.wp.name.clone(),
                pos: arr(e.wp.pos),
                enabled: e.meta.enabled,
                color: WpColor::ALL
                    .iter()
                    .position(|c| *c == e.meta.color)
                    .map_or(7, |i| i as u8),
                death: e.meta.death,
            })
            .collect()
    }

    fn change(&mut self, line: String) -> Result<(), String> {
        self.run(&line)?;
        if self.remote {
            self.outbox.push(format!("/waypoint {line}"));
        }
        Ok(())
    }

    /// 改名；新名为空或与别的路标重名时返回原因。
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        let (old, new) = (norm(old), norm(new));
        let words = old.split(' ').count();
        self.change(format!("rename_name {words} {old} {new}"))
    }

    /// 换颜色。
    pub fn set_color(&mut self, name: &str, color: u8) -> Result<(), String> {
        self.change(format!("color_name {color} {}", norm(name)))
    }

    /// 显示或隐藏。
    pub fn set_enabled(&mut self, name: &str, on: bool) -> Result<(), String> {
        self.change(format!("enable_name {} {}", u8::from(on), norm(name)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::WaypointsSnapshot;

    #[test]
    fn edits_reach_the_server_book_and_hidden_points_stay_listed() {
        let mut server = WaypointsSnapshot::default();
        server.apply(1, "add 1 2 3 iron mine").unwrap();
        server.apply(1, "add 4 5 6 camp").unwrap();
        let mut view = PlayerView::new(1, "base:overworld", false);
        view.adopt_remote(&server.save()).unwrap();
        view.rename("iron mine", "gold  mine").unwrap();
        view.set_color("gold mine", 3).unwrap();
        view.set_enabled("gold mine", false).unwrap();
        assert!(view.rename("gold mine", "CAMP").is_err(), "重名");
        assert!(view.remove("camp"));
        for line in view.take_outbox() {
            let op = line.strip_prefix("/waypoint ").unwrap();
            let op = op.replacen("remove ", "remove_name ", 1);
            server.apply(1, &op).unwrap();
        }
        let mut again = PlayerView::new(1, "base:overworld", false);
        again.load(Some(&server.save())).unwrap();
        assert_eq!(again.marks(), view.marks());
        assert_eq!(again.marks().len(), 1);
        assert_eq!(again.marks()[0].name, "gold mine");
        assert_eq!(again.marks()[0].color, 3);
        assert!(again.list().is_empty(), "隐藏的不上地图");
    }
}
