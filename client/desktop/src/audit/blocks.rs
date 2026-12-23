//! 逐个右键可交互方块：机器、容器、工作台等必须能打开窗口，并截图留证。

use super::Audit;
use glam::Vec3;
use mw_player::FrameInput;
use mw_ui::{Key, Screen};
use mw_world::{BlockId, BlockPos, BlockRegistry, Coord, AIR};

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

    /// 放下 `id` 的格子。整台大机器会朝玩家这边铺开时往远处挪：真实放置不许压住玩家。
    fn place_clear(&mut self, id: BlockId) -> Result<BlockPos, String> {
        let at = self.front_cell();
        crate::audit::put(&mut self.game, at, id)?;
        let back = self.outline(at).0.x.min(0.).round() as Coord;
        if back == 0 {
            return Ok(at);
        }
        crate::audit::put(&mut self.game, at, AIR)?;
        let far = BlockPos::new(at.x - back, at.y, at.z);
        crate::audit::put(&mut self.game, far, id)?;
        Ok(far)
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

    /// 该瞄哪一点：先瞄放下的那一格；整台大机器那一格可能是空的，就在朝玩家的一面上找打得中的点。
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

    fn window_open(&self) -> bool {
        !matches!(self.vui.ui.ui.screen, Screen::Hud)
    }

    fn close_window(&mut self) {
        self.press(Key::Escape);
        self.idle(2);
    }

    /// 放下 `id`，空手右键，返回窗口是否打开。
    pub fn right_click_block(&mut self, id: BlockId, name: &str) -> Result<bool, String> {
        let at = self.place_clear(id)?;
        self.idle(6);
        self.aim(self.aim_point(at));
        self.frame(&FrameInput::default());
        self.frame(&FrameInput {
            use_pressed: true,
            ..FrameInput::default()
        });
        self.idle(2);
        let open = self.window_open();
        if open {
            let shot = format!("window-{}", name.replace(':', "_"));
            self.shot(&shot)?;
            self.close_window();
        }
        crate::audit::put(&mut self.game, at, AIR)?;
        self.idle(2);
        Ok(open)
    }

    /// 所有登记为可交互的方块：机器必须开窗，其余记录结果。
    pub fn usable_blocks(&mut self) -> Result<(), String> {
        self.game.set_flying(false);
        let ids: Vec<(BlockId, String)> = (1..self.game.registry().len() as u32)
            .map(BlockId)
            .filter(|&id| self.game.registry().is_usable(id))
            .filter_map(|id| Some((id, self.game.registry().def(id)?.name.clone())))
            .collect();
        for (id, name) in ids {
            let at = self.front_cell();
            crate::audit::put(&mut self.game, at, id)?;
            self.idle(6);
            #[cfg(feature = "factory")]
            let machine = self.game.industry().is_some_and(|i| i.is_machine(at));
            #[cfg(not(feature = "factory"))]
            let machine = false;
            crate::audit::put(&mut self.game, at, AIR)?;
            let open = self.right_click_block(id, &name)?;
            let station =
                self.game.recipes().all().iter().any(|r| {
                    !r.station.starts_with("vault_") && format!("base:{}", r.station) == name
                });
            if machine || station || name == "base:generator" {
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
