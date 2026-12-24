//! 从 `state` 拆出：`apply`、`remove`、`death_ids` 等。

use super::*;

impl WaypointsSnapshot {
    /// 以 `player` 的身份执行一条命令，返回命令的输出字节。
    pub fn apply(&mut self, player: u64, text: &str) -> Result<Vec<u8>, String> {
        let mut args: Vec<&str> = text.split_ascii_whitespace().collect();
        let mut dim = DEFAULT_DIM.to_owned();
        if let Some(d) = args.first().and_then(|a| a.strip_prefix('@')) {
            if d.is_empty() || d.chars().count() > DIM_MAX {
                return Err("维度标识无效".into());
            }
            dim = d.to_owned();
            args.remove(0);
        }
        match args.as_slice() {
            ["add", x, y, z, name @ ..] => {
                let at = (num(x)?, num(y)?, num(z)?);
                let name = clean(name).ok_or("路标名称不能为空")?;
                let old = self.find(player, &dim, &name).map(|e| e.wp.id);
                if old.is_none() && self.count(player) >= BOOK_MAX {
                    return Err("路标已满".into());
                }
                if let Some(id) = old {
                    self.drop_wp(player, id);
                }
                let id = self.insert(player, &name, at, Meta::new(&dim, false));
                Ok(id.to_le_bytes().to_vec())
            }
            ["remove", id] => self.remove(player, num(id)?),
            ["remove_name", name @ ..] => {
                let name = clean(name).ok_or("路标名称不能为空")?;
                let id = self.find(player, &dim, &name).ok_or("没有这个路标")?.wp.id;
                self.remove(player, id)
            }
            [op @ ("beam" | "team"), id, on] => {
                let (id, on) = (num(id)?, flag(on)?);
                self.edit(player, id, |_| {})?;
                let book = self.books.get_mut(&player).ok_or("没有这个路标")?;
                if *op == "beam" {
                    book.set_beam(id, on);
                } else {
                    book.set_team(id, on);
                }
                Ok(Vec::new())
            }
            ["enable", id, on] => {
                let on = flag(on)?;
                self.edit(player, num(id)?, |m| m.enabled = on)
            }
            ["global", id, on] => {
                let global = flag(on)?;
                self.edit(player, num(id)?, |m| m.global = global)
            }
            ["group", id, grp] => {
                let group = clean_group(grp)?;
                self.edit(player, num(id)?, |m| m.group = group)
            }
            ["color", id, c] => {
                let color = WpColor::from_index(num(c)?).ok_or("颜色编号只能是 0 到 7")?;
                self.edit(player, num(id)?, |m| m.color = color)
            }
            ["icon", id, n] => {
                let icon = num(n)?;
                self.edit(player, num(id)?, |m| m.icon = icon)
            }
            [op @ ("color_name" | "enable_name" | "global_name" | "group_name" | "rename_name"), value, words @ ..] => {
                self.by_name(player, &dim, op, value, words)
            }
            ["select", id] => {
                let id: u32 = num(id)?;
                if id == 0 {
                    self.selected.remove(&player);
                } else {
                    self.edit(player, id, |_| {})?;
                    self.selected.insert(player, id);
                }
                Ok(Vec::new())
            }
            ["death", x, y, z] => self.death(player, &dim, (num(x)?, num(y)?, num(z)?)),
            ["death_hist", x, y, z, keep] => {
                self.death_hist(player, &dim, (num(x)?, num(y)?, num(z)?), flag(keep)?)
            }
            ["clear_deaths"] => {
                let ids = self.death_ids(player, &dim);
                for (_, id) in &ids {
                    self.drop_wp(player, *id);
                }
                Ok((ids.len() as u32).to_le_bytes().to_vec())
            }
            ["home", x, y, z] => {
                let key = (player, dim);
                let known = self.homes.contains_key(&key);
                let mine = self.homes.keys().filter(|k| k.0 == player).count();
                if !known && mine >= HOME_MAX {
                    return Err("家已满".into());
                }
                self.homes.insert(key, (num(x)?, num(y)?, num(z)?));
                Ok(Vec::new())
            }
            ["home_clear"] => {
                self.homes.remove(&(player, dim));
                Ok(Vec::new())
            }
            _ => Err("路标指令无效".into()),
        }
    }

    pub(super) fn remove(&mut self, player: u64, id: u32) -> Result<Vec<u8>, String> {
        if self.drop_wp(player, id) {
            Ok(Vec::new())
        } else {
            Err("没有这个路标".into())
        }
    }

    /// 某维度的死亡点（序号, 编号），序号升序。
    pub(super) fn death_ids(&self, player: u64, dim: &str) -> Vec<(u32, u32)> {
        let mut marks: Vec<(u32, u32)> = self
            .entries(player, dim)
            .into_iter()
            .filter(|e| e.meta.death)
            .filter_map(|e| {
                let n = e.wp.name.strip_prefix(DEATH_PREFIX)?.trim().parse().ok()?;
                Some((n, e.wp.id))
            })
            .collect();
        marks.sort();
        marks
    }

    pub(super) fn death(&mut self, player: u64, dim: &str, at: Pos) -> Result<Vec<u8>, String> {
        let mut marks = self.death_ids(player, dim);
        let next = marks.last().map_or(1, |m| m.0 + 1);
        while marks.len() >= DEATH_KEEP {
            let (_, id) = marks.remove(0);
            self.drop_wp(player, id);
        }
        if self.count(player) >= BOOK_MAX {
            return Err("路标已满".into());
        }
        let name = format!("{DEATH_PREFIX} {next}");
        let id = self.insert(player, &name, at, Meta::new(dim, true));
        Ok(id.to_le_bytes().to_vec())
    }

    /// 记死亡点并把同维度既有死亡点转为普通路标；`keep` 为假时按 [`DEATH_KEEP`] 清理最旧的自动命名死亡记录。
    pub(super) fn death_hist(
        &mut self,
        player: u64,
        dim: &str,
        at: Pos,
        keep: bool,
    ) -> Result<Vec<u8>, String> {
        let mut named: Vec<(u32, u32)> = self
            .entries(player, dim)
            .into_iter()
            .filter_map(|e| {
                let n = e.wp.name.strip_prefix(DEATH_PREFIX)?.trim().parse().ok()?;
                Some((n, e.wp.id))
            })
            .collect();
        named.sort();
        let next = named.last().map_or(1, |m| m.0 + 1);
        let demote: Vec<u32> = self
            .entries(player, dim)
            .into_iter()
            .filter(|e| e.meta.death)
            .map(|e| e.wp.id)
            .collect();
        if !keep {
            let mut trim = named;
            let mut left = self.count(player);
            while trim.len() >= DEATH_KEEP {
                let (_, id) = trim.remove(0);
                if self.drop_wp(player, id) {
                    left = left.saturating_sub(1);
                }
            }
            if left >= BOOK_MAX {
                return Err("路标已满".into());
            }
        } else if self.count(player) >= BOOK_MAX {
            return Err("路标已满".into());
        }
        if let Some(metas) = self.meta.get_mut(&player) {
            for id in demote {
                if let Some(m) = metas.get_mut(&id) {
                    m.death = false;
                }
            }
        }
        let name = format!("{DEATH_PREFIX} {next}");
        let id = self.insert(player, &name, at, Meta::new(dim, true));
        Ok(id.to_le_bytes().to_vec())
    }
}
