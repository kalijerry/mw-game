//! 地图菜单与管理列表要的那部分视图：列当前或全部维度路标（含隐藏的），按名字改名、换色、显隐。

use super::{arr, norm, PlayerView};
use crate::Entry;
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
    /// 是否全局路标（为真始终可见；为假为局部路标，受渲染距离限制）。
    pub global: bool,
    /// 所属分组名；空串表示未分组。
    pub group: String,
}

/// 带所属维度的路标条目（用于跨维度管理列表）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DimMark {
    /// 所在维度标识。
    pub dim: String,
    /// 路标编号（玩家内唯一，用于默认排序）。
    pub id: u32,
    /// 路标和它的地图属性。
    pub mark: Mark,
}

fn to_mark(e: Entry<'_>) -> Mark {
    Mark {
        name: e.wp.name.clone(),
        pos: arr(e.wp.pos),
        enabled: e.meta.enabled,
        color: WpColor::ALL
            .iter()
            .position(|c| *c == e.meta.color)
            .map_or(7, |i| i as u8),
        death: e.meta.death,
        global: e.meta.global,
        group: e.meta.group.clone(),
    }
}

impl PlayerView {
    /// 当前维度的全部路标，含隐藏的，按编号升序。
    pub fn marks(&self) -> Vec<Mark> {
        self.snap
            .entries(self.player, &self.dim)
            .into_iter()
            .map(to_mark)
            .collect()
    }

    /// 全部维度的路标，含隐藏的，按（维度, 编号）升序。
    pub fn all_marks(&self) -> Vec<DimMark> {
        self.snap
            .all_entries(self.player)
            .into_iter()
            .map(|e| DimMark {
                dim: e.meta.dim.clone(),
                id: e.wp.id,
                mark: to_mark(e),
            })
            .collect()
    }

    /// 全部出现过的维度标识，升序去重。
    pub fn dims(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .snap
            .all_entries(self.player)
            .into_iter()
            .map(|e| e.meta.dim.clone())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// 全部非空路标分组名，升序去重。
    pub fn groups(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .snap
            .all_entries(self.player)
            .into_iter()
            .map(|e| e.meta.group.clone())
            .filter(|g| !g.is_empty())
            .collect();
        out.sort();
        out.dedup();
        out
    }

    fn run_in(&mut self, dim: &str, text: &str) -> Result<Vec<u8>, String> {
        let out = self.snap.apply(self.player, &format!("@{dim} {text}"))?;
        self.dirty = true;
        Ok(out)
    }

    fn change_in(&mut self, dim: &str, line: String) -> Result<(), String> {
        self.run_in(dim, &line)?;
        if self.remote {
            let cmd = if dim == self.dim {
                format!("/waypoint {line}")
            } else {
                format!("/waypoint @{dim} {line}")
            };
            self.outbox.push(cmd);
        }
        Ok(())
    }

    /// 在指定维度新建或覆盖同名路标，并设置初始颜色与显隐状态。
    pub fn add_with(
        &mut self,
        dim: &str,
        name: &str,
        at: [Coord; 3],
        color: u8,
        enabled: bool,
    ) -> Result<(), String> {
        let [x, y, z] = at;
        let name = norm(name);
        let dim = dim.to_owned();
        self.run_in(&dim, &format!("add {x} {y} {z} {name}"))?;
        if self.remote {
            let cmd = if dim == self.dim {
                format!("/waypoint at {x} {y} {z} {name}")
            } else {
                format!("/waypoint @{dim} at {x} {y} {z} {name}")
            };
            self.outbox.push(cmd);
        }
        if color != 7 {
            self.set_color_in(&dim, &name, color)?;
        }
        if !enabled {
            self.set_enabled_in(&dim, &name, false)?;
        }
        Ok(())
    }

    /// 在指定维度按名字删除路标，返回是否删到。
    pub fn remove_in(&mut self, dim: &str, name: &str) -> bool {
        let name = norm(name);
        let done = self.run_in(dim, &format!("remove_name {name}")).is_ok();
        if done && self.remote {
            let cmd = if dim == self.dim {
                format!("/waypoint remove {name}")
            } else {
                format!("/waypoint @{dim} remove {name}")
            };
            self.outbox.push(cmd);
        }
        done
    }

    /// 改名；新名为空或与同维度别的路标重名时返回原因。
    pub fn rename(&mut self, old: &str, new: &str) -> Result<(), String> {
        let dim = self.dim.clone();
        self.rename_in(&dim, old, new)
    }

    /// 在指定维度改名。
    pub fn rename_in(&mut self, dim: &str, old: &str, new: &str) -> Result<(), String> {
        let (old, new) = (norm(old), norm(new));
        let words = old.split(' ').count();
        self.change_in(dim, format!("rename_name {words} {old} {new}"))
    }

    /// 换颜色。
    pub fn set_color(&mut self, name: &str, color: u8) -> Result<(), String> {
        let dim = self.dim.clone();
        self.set_color_in(&dim, name, color)
    }

    /// 在指定维度换颜色。
    pub fn set_color_in(&mut self, dim: &str, name: &str, color: u8) -> Result<(), String> {
        self.change_in(dim, format!("color_name {color} {}", norm(name)))
    }

    /// 显示或隐藏。
    pub fn set_enabled(&mut self, name: &str, on: bool) -> Result<(), String> {
        let dim = self.dim.clone();
        self.set_enabled_in(&dim, name, on)
    }

    /// 在指定维度显示或隐藏。
    pub fn set_enabled_in(&mut self, dim: &str, name: &str, on: bool) -> Result<(), String> {
        self.change_in(dim, format!("enable_name {} {}", u8::from(on), norm(name)))
    }

    /// 设为全局（`true`）或局部（`false`）。
    pub fn set_global(&mut self, name: &str, global: bool) -> Result<(), String> {
        let dim = self.dim.clone();
        self.set_global_in(&dim, name, global)
    }

    /// 在指定维度设为全局（`true`）或局部（`false`）。
    pub fn set_global_in(&mut self, dim: &str, name: &str, global: bool) -> Result<(), String> {
        self.change_in(
            dim,
            format!("global_name {} {}", u8::from(global), norm(name)),
        )
    }

    /// 设置当前维度指定路标的分组（空串或 `"-"` 表示清除分组）。
    pub fn set_group(&mut self, name: &str, group: &str) -> Result<(), String> {
        let dim = self.dim.clone();
        self.set_group_in(&dim, name, group)
    }

    /// 在指定维度设置路标分组（空串或 `"-"` 表示清除分组）。
    pub fn set_group_in(&mut self, dim: &str, name: &str, group: &str) -> Result<(), String> {
        let trimmed = group.trim();
        let token = if trimmed.is_empty() || trimmed == "-" {
            "-"
        } else {
            trimmed
        };
        self.change_in(dim, format!("group_name {token} {}", norm(name)))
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

    #[test]
    fn cross_dimension_marks_can_be_listed_edited_and_removed() {
        let mut server = WaypointsSnapshot::default();
        server.apply(1, "@base:overworld add 1 2 3 home").unwrap();
        server.apply(1, "@base:nether add 9 8 7 fort").unwrap();
        let mut view = PlayerView::new(1, "base:overworld", false);
        view.adopt_remote(&server.save()).unwrap();
        assert_eq!(view.dims(), ["base:nether", "base:overworld"]);
        assert_eq!(view.all_marks().len(), 2);
        view.set_color_in("base:nether", "fort", 4).unwrap();
        view.set_enabled_in("base:nether", "fort", false).unwrap();
        view.rename_in("base:nether", "fort", "citadel").unwrap();
        assert!(view.remove_in("base:nether", "citadel"));
        let out = view.take_outbox();
        assert_eq!(
            out,
            [
                "/waypoint @base:nether color_name 4 fort",
                "/waypoint @base:nether enable_name 0 fort",
                "/waypoint @base:nether rename_name 1 fort citadel",
                "/waypoint @base:nether remove citadel",
            ]
        );
        assert_eq!(view.all_marks().len(), 1);
        assert_eq!(view.all_marks()[0].dim, "base:overworld");
    }
}
