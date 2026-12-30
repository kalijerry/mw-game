//! 从 `gameui` 拆出：`run_with`。

use super::*;

impl GameUi {
    /// 只装资源，不送按键、不走界面时钟。没有经过加载页的入口由首帧补上。
    pub(crate) fn prepare_assets(
        &mut self,
        ctx: &egui::Context,
        blocks: impl FnOnce() -> Result<crate::block_icons::BlockIcons, String>,
    ) {
        if self.icons.is_none() {
            let mut icons = crate::probe::timed("ui.icons", || {
                PackIcons::load(ctx, &crate::voxel_pack::stack_dirs(), &self.items)
            });
            // 画图用的整套方块贴图随图标来源保留到退出世界。
            let blocks = blocks().map_err(|e| eprintln!("方块图标：{e}")).ok();
            let draw = move |name: &str| {
                let icon = blocks.as_ref()?.draw(&format!("base:{name}"))?;
                Some((icon.width as usize, icon.px))
            };
            if self.background_icons {
                icons = icons.with_background(draw);
            } else {
                icons.fill(draw);
            }
            self.icons = Some(icons);
        }
        if self.skin.is_none() {
            self.skin = Some(Arc::new(crate::probe::timed("ui.skin", || {
                crate::storage::gui_skin(ctx)
            })));
        }
    }

    /// 同 [`run`](Self::run)，机器界面打开时用 `machine` 提供格子内容。
    pub fn run_with(&mut self, ctx: &egui::Context, machine: Option<&mut dyn MachineModel>) {
        let mut machine = machine;
        let rect = ctx.content_rect();
        let points = (rect.width(), rect.height());
        // 自动档取放得下的最大整数倍；手动值放不下时降档。
        let scale = mw_ui::effective_scale(self.ui.settings.gui_scale, points);
        if !self.active {
            // 别的面板接管后，关掉还开着的界面。
            self.ui.close();
            return;
        }
        self.prepare_assets(ctx, || {
            crate::probe::timed("ui.block_icons", crate::block_icons::BlockIcons::load)
        });
        let data = Data {
            items: &self.items,
            recipes: &self.recipes,
        };
        if points != self.points || scale != self.scale {
            (self.points, self.scale) = (points, scale);
            self.translator.set_scale(scale);
            self.ui.set_scale(scale);
            self.ui.resize((points.0 / scale, points.1 / scale));
        }
        let (events, time) = ctx.input(|i| (i.events.clone(), i.time));
        self.ui.set_creative(self.host.mode() == Mode::Creative);
        let typing = self.typing();
        self.translator.keys =
            mw_uipaint::KeyMap::from_binds(&self.ui.settings.keys, self.ui.recipes_enabled());
        let hud_only = !self.ui.wants_pointer();
        self.translator.window_open = !hud_only;
        let extra = std::mem::take(&mut self.extra_events);
        for ev in self
            .bridge
            .events(&mut self.translator, &events, time, typing, extra)
        {
            // 没有界面打开时，只认 Esc、E、U、F 与纯视觉 Tick，其余输入留给游戏。
            if hud_only && !tick::allowed_in_hud(&ev) {
                continue;
            }
            let got = match machine.as_mut() {
                Some(m) => self
                    .ui
                    .event(&ev, &data, self.host.inv_mut(), Some(&mut **m)),
                None => self.ui.event(&ev, &data, self.host.inv_mut(), None),
            };
            if got.contains(&UiAction::BookmarksChanged) {
                if let Err(e) = crate::storage::save_bookmarks(self.ui.bookmarks()) {
                    eprintln!("{e}");
                }
            }
            self.actions.extend(got);
        }
        self.bridge
            .sync(ctx, self.ui.settings.look(), self.skin.as_deref());
        let icons: &dyn IconSource = match &self.icons {
            Some(icons) => {
                for problem in icons.take_problems() {
                    eprintln!("材质包图标：{problem}");
                }
                icons
            }
            None => &FlatIcons,
        };
        self.sounds.extend(self.ui.take_sounds());
        crate::probe::timed("ui.inventory.layout", || {
            self.list.clear();
            crate::agent::ui_tree::prepare_frame(ctx, &mut self.list);
            let shown = machine.as_deref();
            self.ui
                .draw_screen(&data, self.host.inv(), shown, &mut self.list);
            let dt = ctx.input(|i| i.unstable_dt).clamp(0.0, 0.25);
            if self.hud && matches!(self.ui.screen, Screen::Hud) {
                let size = (points.0 / scale, points.1 / scale);
                let survival = self.host.mode() != Mode::Creative;
                let inv = self.host.inv();
                let alpha = self.held_fade.step(
                    inv.selected,
                    inv.held().map(|s| s.item),
                    dt,
                    self.ui.settings.accessibility.reduced_motion,
                );
                self.ui.draw_hud_with_state(
                    &data,
                    inv,
                    size,
                    survival,
                    None,
                    alpha,
                    &mut self.list,
                );
            }
        });
        crate::agent::set_ui_snapshot(&self.list, scale);
        crate::agent::ui_tree::record_draw_list(&self.list, scale);
        let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-ui"));
        crate::probe::timed("ui.inventory.paint", || {
            self.painted.paint_with_skin(
                &ctx.layer_painter(layer),
                &mut self.list,
                scale,
                egui::Vec2::ZERO,
                icons,
                self.skin.as_deref(),
            );
        });
    }
}
