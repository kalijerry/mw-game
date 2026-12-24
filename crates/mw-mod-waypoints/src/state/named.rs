//! 按名字改路标的命令：换色、显隐、改名。

use super::{clean, clean_group, flag, num, WaypointsSnapshot};
use mw_items::tools_map_waypoints_later::WpColor;

impl WaypointsSnapshot {
    pub(super) fn by_name(
        &mut self,
        player: u64,
        dim: &str,
        op: &str,
        value: &str,
        words: &[&str],
    ) -> Result<Vec<u8>, String> {
        let split = match op {
            "rename_name" => num::<usize>(value)?.min(words.len()),
            _ => words.len(),
        };
        let (old, new) = words.split_at(split);
        let old = clean(old).ok_or("路标名称不能为空")?;
        let id = self.find(player, dim, &old).ok_or("没有这个路标")?.wp.id;
        match op {
            "color_name" => {
                let color = WpColor::from_index(num(value)?).ok_or("颜色编号只能是 0 到 7")?;
                self.edit(player, id, |m| m.color = color)
            }
            "enable_name" => {
                let on = flag(value)?;
                self.edit(player, id, |m| m.enabled = on)
            }
            "global_name" => {
                let global = flag(value)?;
                self.edit(player, id, |m| m.global = global)
            }
            "group_name" => {
                let group = clean_group(value)?;
                self.edit(player, id, |m| m.group = group)
            }
            _ => {
                let new = clean(new).ok_or("路标名称不能为空")?;
                if self.find(player, dim, &new).is_some_and(|e| e.wp.id != id) {
                    return Err("已经有同名路标".into());
                }
                let book = self.books.get_mut(&player).ok_or("没有这个路标")?;
                book.rename(id, &new);
                Ok(Vec::new())
            }
        }
    }
}
