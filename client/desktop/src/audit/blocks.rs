//! 逐个右键可交互方块：机器、容器、工作台等必须能打开窗口，并截图留证。

use super::Audit;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR};

/// 按登记顺序切成连续的两段，奇数个时后一段多一个。
pub(super) enum BlockSet {
    All,
    First,
    Second,
}

impl BlockSet {
    fn select<T>(self, items: &[T]) -> &[T] {
        let (first, second) = items.split_at(items.len() / 2);
        match self {
            Self::All => items,
            Self::First => first,
            Self::Second => second,
        }
    }
}

/// 把玩家身高内最靠前的一格对准玩家。高处悬臂不挡人，不能拿来决定退多远。
fn align_body(front: BlockPos, offsets: impl Iterator<Item = [i32; 3]>) -> BlockPos {
    let [x, _, z] = std::iter::once([0; 3])
        .chain(offsets)
        .filter(|d| d[1] <= 1)
        .min_by_key(|[x, y, z]| (*x, *y, z.abs()))
        .unwrap_or_default();
    front.offset([-x, 0, -z])
}

impl Audit {
    /// 玩家前方 2 格、脚下同一层的格子。
    fn front_cell(&self) -> BlockPos {
        let f = self.game.player().body.pos;
        BlockPos::new(
            f.x.floor() as Coord + 2,
            f.y.floor() as Coord,
            f.z.floor() as Coord,
        )
    }

    /// 大机器的主格可能偏在一边，摆放时让近处机身在正常射程内。
    fn place_clear(&mut self, id: BlockId) -> Result<BlockPos, String> {
        let at = self.front_cell();
        self.clear_around(at)?;
        let target = match self.game.registry().body(id) {
            Some(mw_world::Body::Home(cells)) => align_body(at, cells.iter().map(|c| c.at)),
            _ => at,
        };
        self.put(target, id)?;
        Ok(target)
    }

    /// 整台占的范围，相对 `at`：小件是线框的那几个盒子，大机器是整台的外框。
    fn outline(&self, at: BlockPos) -> (Vec3, Vec3) {
        let shape = self.game.outline_groups([at.x, at.y, at.z]);
        shape
            .iter()
            .flatten()
            .map(|&(lo, hi)| (Vec3::from(lo), Vec3::from(hi)))
            .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
            .unwrap_or((Vec3::ZERO, Vec3::ONE))
    }

    /// 该瞄哪一点：先瞄主格形状中心；整机再按距离试探可点中的所属格子。
    fn aim_point(&self, at: BlockPos) -> Vec3 {
        let (min, max) = self.outline(at);
        let corner = Vec3::new(at.x as f32, at.y as f32, at.z as f32);
        let shape = self.game.outline_groups([at.x, at.y, at.z]);
        let (lo, hi) = shape
            .first()
            .and_then(|g| g.first())
            .map_or(([0.; 3], [1.; 3]), |&shape| shape);
        // 瞄实际形状的中心：充电垫这类矮方块，瞄格子中心会从上面越过去。
        let unit = |v: [f32; 3]| Vec3::from(v).clamp(Vec3::ZERO, Vec3::ONE);
        let mid = (unit(lo) + unit(hi)) * 0.5;
        if min.cmpge(Vec3::ZERO).all() && max.cmple(Vec3::ONE).all() {
            return corner + mid;
        }
        let eye = self.game.player().body.pos.as_vec3() + Vec3::Y * 1.62;
        if let Some(hit) = self.aim_body_cell(at, eye) {
            return hit;
        }
        let face = (0..8).flat_map(|y| (-6..=6).map(move |z| (y as f32 * 0.4, z as f32 * 0.3)));
        std::iter::once(corner + mid)
            .chain(face.map(|(y, z)| corner + Vec3::new(min.x + 0.5, y + 0.2, z + 0.5)))
            .find(|&p| {
                let hit = self.game.pick_far(eye, (p - eye).normalize_or_zero(), 5.);
                hit.is_some_and(|h| {
                    let cell = BlockPos::new(h[0], h[1], h[2]);
                    // 地面以上、这个平地世界里挡着的实心格只会是这台机器的部件。
                    cell == at || (h[1] >= at.y && self.game.block(cell) != Some(AIR))
                })
            })
            .unwrap_or(corner + mid)
    }

    /// 在整机的所有所属格里按距离挑一个准星够得着且确实归属 `at` 的点。
    fn aim_body_cell(&self, at: BlockPos, eye: Vec3) -> Option<Vec3> {
        let block = self.game.block(at)?;
        let Some(mw_world::Body::Home(cells)) = self.game.registry().body(block) else {
            return None;
        };
        let mut candidates: Vec<BlockPos> = std::iter::once(at)
            .chain(cells.iter().map(|c| at.offset(c.at)))
            .collect();
        let center_of =
            |c: BlockPos| Vec3::new(c.x as f32 + 0.5, c.y as f32 + 0.5, c.z as f32 + 0.5);
        candidates.retain(|&c| center_of(c).distance(eye) <= 5.5);
        candidates.sort_by(|&a, &b| {
            center_of(a)
                .distance_squared(eye)
                .total_cmp(&center_of(b).distance_squared(eye))
        });
        for cell in candidates {
            for h in [0.05, 0.35, 0.7, 0.95] {
                let p = Vec3::new(cell.x as f32 + 0.5, cell.y as f32 + h, cell.z as f32 + 0.5);
                let dir = (p - eye).normalize_or_zero();
                if self.hits_firmly(at, eye, dir) {
                    return Some(p);
                }
            }
        }
        None
    }

    /// 准星稍偏一点仍点得中这台机器。视线正好擦着形状边缘时，实际朝向的舍入误差就会让它落空。
    fn hits_firmly(&self, at: BlockPos, eye: Vec3, dir: Vec3) -> bool {
        const OFF: f32 = 0.005;
        [Vec3::ZERO, Vec3::Y, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z]
            .iter()
            .all(|&side| {
                let hit = self.game.pick_far(eye, dir + side * OFF, 5.0);
                hit.is_some_and(|h| {
                    let cell = BlockPos::new(h[0], h[1], h[2]);
                    cell == at || self.game.machine_home(cell) == at
                })
            })
    }

    pub(super) fn window_open(&self) -> bool {
        !matches!(self.vui.ui.ui.screen, Screen::Hud) || self.vui.ui.ui.site_open()
    }

    fn close_window(&mut self) {
        self.press(Key::Escape);
        self.idle(2);
    }

    /// 对已经摆在 `at` 的方块空手右键，返回窗口是否打开。
    fn right_click_placed(&mut self, at: BlockPos, name: &str) -> Result<bool, String> {
        // 摆好后已同步并等到机器查询回话，右键之后仍需等服务端确认。
        self.aim(self.aim_point(at));
        self.frame(&FrameInput::default());
        self.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        self.sync();
        let open = self.window_open();
        if open {
            let shot = format!("window-{}", name.replace(':', "_"));
            self.shot(&shot)?;
            self.close_window();
        }
        Ok(open)
    }

    /// 所有登记为可交互的方块：机器必须开窗，其余记录结果。
    pub(super) fn usable_blocks(&mut self, set: BlockSet) -> Result<(), String> {
        self.game.set_flying(false);
        let ids: Vec<(BlockId, String)> = (1..self.game.registry().len() as u32)
            .map(BlockId)
            .filter(|&id| self.game.registry().is_usable(id))
            .filter_map(|id| Some((id, self.game.registry().def(id)?.name.clone())))
            .filter(|(_, name)| super::listed(name))
            .collect();
        for (id, name) in set.select(&ids) {
            let id = *id;
            let short = name.trim_start_matches("base:");
            let items = self.game.items();
            let item = items.ids().map(|i| items.get(i));
            let shown = { item }
                .filter(|d| d.key == *name || d.key == short)
                .map(mw_ui::i18n::item_def_name)
                .next();
            if shown.is_some_and(|t| t.is_ascii()) {
                self.fail(&format!("{name} 没有中文名"));
            }
            let at = self.place_clear(id)?;
            self.sync();
            let machine = self.is_machine(at)?;
            // 查询前就被拆掉的整机会被误当成无需开窗的普通方块。
            let body = matches!(self.game.registry().body(id), Some(mw_world::Body::Home(_)));
            let missing = body && self.game.block(at) != Some(id);
            let open = self.right_click_placed(at, name)?;
            self.put(at, AIR)?;
            self.idle(2);
            let station = self.game.recipes().all().iter().any(|r| {
                !r.station.starts_with("vault_") && format!("base:{}", r.station) == *name
            });
            #[cfg(feature = "factory")]
            let status_only = mw_play::is_status_only(name);
            #[cfg(not(feature = "factory"))]
            let status_only = false;
            if missing {
                self.fail(&format!("{name} 右键前整机主格已丢失"));
            } else if name != "base:creative_source" && !status_only && (machine || station)
                || name == "base:generator"
            {
                // 创造电源右键直接换档，没有窗口。
                self.check(open, &format!("{name} 右键必须打开窗口"));
            } else if open {
                self.ok(&format!("可交互方块 {name} 右键打开窗口"));
            } else {
                self.lines.push(format!(
                    "- 提示　{name} 可交互但右键没有窗口（门、开关类属正常）"
                ));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{align_body, BlockPos, BlockSet};

    #[test]
    fn aligns_the_low_body_even_with_an_overhang_and_an_offset_base() {
        let front = BlockPos::new(2, 65, 0);
        let cells = [[-11, 4, 4], [-7, 0, 6], [-7, 0, 5], [-6, 1, 0]];
        let home = align_body(front, cells.into_iter());
        assert_eq!(home.offset([-7, 0, 5]), front);
        assert_eq!(align_body(front, [[-11, 4, 4]].into_iter()), front);
    }

    #[test]
    fn halves_cover_every_usable_block_once_in_registry_order() {
        for count in [0, 1, 2, 3, 2496, 2497] {
            let ids: Vec<_> = (0..count).collect();
            let first = BlockSet::First.select(&ids);
            let second = BlockSet::Second.select(&ids);
            assert_eq!([first, second].concat(), BlockSet::All.select(&ids));
            assert!(first.len().abs_diff(second.len()) <= 1);
        }
    }
}
