//! 从 `loading` 拆出：`start_worker_if_waiting`、`draw`。

use super::*;

/// 高档以上要体素网格：追踪倒影和爆炸画面用它。运行中换档仍走网格的重建入口。
fn needs_grid(tier: Tier) -> bool {
    crate::blast_view::shown_at(tier)
}

impl LoadingScene {
    pub(super) fn start_worker_if_waiting(&mut self) {
        if !self.coord.mark_first_frame_drawn() {
            return;
        }
        if let Some(job) = self.pending_job.take() {
            let tier = shaders::startup_tier(
                self.tier,
                self.settings.shaders,
                crate::fast_raster::enabled(),
            );
            let prepare_grid = needs_grid(tier) && self.shell.gpu.as_wgpu_mut().is_some();
            self.rx = Some(spawn_worker(
                self.job_id,
                job,
                prepare_grid,
                self.cancel.clone(),
                self.created_slot.clone(),
            ));
        }
    }

    pub(super) fn draw(&mut self) -> Result<Option<LoadingOutcome>, String> {
        let size = self.shell.window.inner_size();
        if self.shell.pacer.hidden() || size.width == 0 || size.height == 0 {
            return Ok(self.poll_background());
        }
        let now = Instant::now();
        let dt = now
            .saturating_duration_since(self.last_anim)
            .as_secs_f32()
            .min(MAX_ANIM_DT_SECS);
        self.last_anim = now;
        self.shell
            .sfx
            .tick_ctx((dt * 1000.0) as u32, crate::sfx::tap::AudioContext::Loading);
        self.coord.ui.advance(dt);
        let first_frame = self.coord.step == LoadStep::WaitingFirstFrame;
        if !first_frame {
            if let Some(outcome) = self.poll_background() {
                return Ok(Some(outcome));
            }
        }
        self.screen.state = self.coord.ui.clone();
        let ctx = self.shell.gui.egui_ctx().clone();
        let mut raw = self.shell.gui.take_egui_input(&self.shell.window);
        self.shell.gpu.map_pointer(&mut raw);
        let (mut cancel, mut list, mut scale) = (false, DrawList::default(), self.scale);
        let full = ctx.run_ui(raw, |root| {
            let c = root.ctx();
            let rect = c.content_rect();
            let points = (rect.width(), rect.height());
            scale = mw_ui::effective_scale(self.settings.gui_scale, points);
            if points != self.points || scale != self.scale {
                (self.points, self.scale) = (points, scale);
                self.translator.set_scale(scale);
            }
            let view = (points.0 / scale, points.1 / scale);
            let (input, time) = c.input(|i| (i.events.clone(), i.time));
            let tick = mw_ui::UiEvent::Tick {
                dt: mw_ui::clamp_dt(dt),
            };
            cancel |= self.screen.event(view, &tick) == Some(LoadingAction::Cancel);
            for ev in self.translator.translate(&input, time, false) {
                cancel |= self.screen.event(view, &ev) == Some(LoadingAction::Cancel);
            }
            self.shell.sfx.play_ui_sounds(self.screen.take_sounds());
            self.screen.draw(view, &self.settings, &mut list);
            let layer = egui::LayerId::new(egui::Order::Foreground, egui::Id::new("mw-loading"));
            crate::agent::ui_tree::paint_loading(
                &c.layer_painter(layer),
                &list,
                scale,
                egui::Vec2::ZERO,
                &FlatIcons,
                Some(&self.shell.skin),
            );
        });
        if cancel {
            self.shell.gpu.apply_egui_textures(full.textures_delta);
            self.cancel();
            return Ok(Some(LoadingOutcome::Cancelled));
        }
        self.draw_with_shot(&ctx, full)?;
        if first_frame {
            self.start_worker_if_waiting();
            self.shell.pacer.reset_frame();
        } else {
            self.shell
                .pacer
                .finish_frame(now, Instant::now(), LOADING_FPS);
        }
        Ok(None)
    }
}

#[test]
fn tiers_that_use_the_grid_preload_materials() {
    let tiers = [
        Tier::Baseline,
        Tier::Low,
        Tier::Medium,
        Tier::High,
        Tier::Top,
    ];
    assert_eq!(tiers.map(needs_grid), [false, false, false, true, true]);
}
