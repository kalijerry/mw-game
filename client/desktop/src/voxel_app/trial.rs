//! 功能试玩：现搭场景存档、开局，再把场景要的模式、背包、朝向和进场提示装上。
//!
//! 场景本身在 `mw-trials`；存档放在数据目录的 `trials/` 下，不进世界列表，每次进入都重搭。

use super::shell::{fresh_seed, App, Launch, Scene, Shell};
#[cfg(feature = "trials")]
use super::Play;
use winit::event_loop::ActiveEventLoop;

#[cfg(feature = "trials")]
mod tour;
#[cfg(feature = "trials")]
pub(super) use tour::TourState;

#[cfg(not(feature = "trials"))]
impl super::Play {
    pub(super) fn tour_signs(&self, _: glam::DVec3) -> Vec<(glam::DVec3, String)> {
        Vec::new()
    }
}

/// 标题菜单里按类别列出的场景。
pub(super) fn groups() -> Vec<mw_ui::TrialGroup> {
    #[cfg(feature = "trials")]
    return mw_trials::GROUPS
        .iter()
        .map(|g| mw_ui::TrialGroup {
            id: g.id,
            trials: g.trials.iter().map(|t| t.id).collect(),
        })
        .collect();
    #[cfg(not(feature = "trials"))]
    Vec::new()
}

impl App {
    #[cfg(feature = "trials")]
    pub(super) fn start_trial(&mut self, events: &ActiveEventLoop, shell: Shell, id: &str) {
        let built = mw_trials::find(id)
            .ok_or_else(|| id.to_owned())
            .and_then(|trial| {
                let dir = crate::storage::trial_dir(trial.id)?;
                mw_trials::build(trial.id, &dir)?;
                // 场景由服务端布景，机器状态只有服务端认得全，所以不看单机开关。
                super::hosting::hand_over_trial(&dir)?;
                Ok((trial, dir))
            });
        let (trial, dir) = match built {
            Ok(built) => built,
            Err(e) => return self.back_to_title(events, shell, failed(&e)),
        };
        let profile = mw_play::WorldProfile::stable();
        let seed = fresh_seed();
        // 本地服务器要开服、连接、等出生，和打开存档走同一个加载页。
        self.start_loading_launch(
            shell,
            Launch::Local {
                dir: Some(dir),
                seed,
                profile,
                creative: false,
                packs: None,
                edition: Default::default(),
                is_new: false,
                preset: None,
                gamerules: None,
                world_options: None,
            },
        );
        if let Some(Scene::Loading(loading)) = &mut self.scene {
            loading.for_trial(trial);
        }
    }

    #[cfg(not(feature = "trials"))]
    pub(super) fn start_trial(&mut self, events: &ActiveEventLoop, shell: Shell, id: &str) {
        let _ = (fresh_seed, Scene::Title);
        self.back_to_title(events, shell, failed(id));
    }
}

impl super::Play {
    /// 场景钉住了天气时，游戏自己换掉就换回来。
    pub(super) fn hold_weather(&mut self) {
        let Some(want) = self.weather.held else {
            return;
        };
        if !self.game.weather_id().ends_with(want) {
            if let Err(e) = self.game.set_weather(want) {
                self.set_notice(e);
                self.weather.held = None;
            }
        }
    }
}

fn failed(error: &str) -> String {
    mw_ui::i18n::tr_args("desk.trial.failed", &[("error", error)])
}

#[cfg(feature = "trials")]
impl Play {
    pub(super) fn enter_trial(&mut self, trial: &'static mw_trials::Trial) {
        if trial.id == mw_trials::MAP_ID {
            self.tour = Some(tour::TourState::new(self.game.vertical_view()));
        }
        self.apply_trial_look(trial);
        // 本地服务器上的世界归服务端管：攒下指令，进了场再发。
        if self.host.is_some() {
            self.entry_commands = trial.commands();
        } else {
            for &(item, count) in trial.items {
                if let Err(e) = self.vui.ui.give(item, count) {
                    self.set_notice(e);
                }
            }
        }
        self.finish_trial_entry(trial);
    }

    pub(super) fn apply_trial_look(&mut self, trial: &'static mw_trials::Trial) {
        use crate::survival::Mode;
        let mode = if trial.creative {
            Mode::Creative
        } else {
            Mode::Survival
        };
        self.vui.ui.set_mode(mode);
    }

    pub(super) fn finish_trial_entry(&mut self, trial: &'static mw_trials::Trial) {
        if let Some(chunks) = trial.vertical_view() {
            self.game.set_vertical_view(chunks);
            self.sync_host_range(self.game.view_distance());
            // 雾按水平视距算，塔顶离得远会融进天色；只把雾推远，水平加载范围不变。
            self.gpu.fit_fog(chunks);
        }
        self.game.allow_flight(trial.creative);
        self.game.set_flying(trial.flying);
        let look = &mut self.game.player_mut().look;
        (look.yaw, look.pitch) = trial.look;
        let mut note = None;
        if let Some(view) = trial.view() {
            self.stand_at_view(&view);
        }
        let top = matches!(
            self.gpu.active_tier(),
            crate::render_host::HostShaderTier::Top | crate::render_host::HostShaderTier::Cinema
        );
        if trial.top_tier && !top {
            let text = mw_ui::i18n::tr("desk.trial.no_top");
            self.set_notice(text.clone());
            note = Some(text);
        }
        if trial.sweeps() {
            self.demo_generation();
        }
        if trial.chain_mining() {
            self.enable_chain_mining();
        }
        self.overlay.show_trial(trial.id, note);
        self.sync_cursor();
    }

    /// 画面和本地服务器一起换上连锁挖掘规则。
    fn enable_chain_mining(&mut self) {
        let rules = mw_play::ChainRules::ON;
        self.game.set_chain_rules(rules);
        if let Some(host) = &self.host {
            if let Err(e) = host.set_chain_rules(rules) {
                self.set_notice(format!("{e:#}"));
            }
        }
    }

    /// 站到景观对比图的机位上：位置、朝向、时刻、天气和视距都照它来。之后可以自由走动。
    fn stand_at_view(&mut self, view: &mw_play::VistaView) {
        // 本地服务器上的位置、时间和天气走指令，这里只装画面。
        if self.host.is_none() {
            let eye = glam::Vec3::from(view.eye);
            let height = self.game.player().body.eye_height;
            self.game.teleport(eye - glam::Vec3::Y * height);
        }
        let look = &mut self.game.player_mut().look;
        (look.yaw, look.pitch) = (view.yaw.to_radians(), view.pitch.to_radians());
        self.game.set_time_hours(view.hours);
        self.game.set_time_frozen(true);
        if self.host.is_none() {
            self.weather.held = Some(view.weather);
            self.hold_weather();
        }
        self.weather.dry = view.dry;
        // 玩家自己的视距更远就不缩。改设置会回到玩家的视距。
        let settings = &self.vui.ui.ui.settings;
        let radius = (settings.render_distance as i32).max(view.chunks.0);
        let detail = crate::fast_raster::detail(settings.detail_distance) as i32;
        self.game.set_view_distance(radius, detail);
        self.gpu.fit_fog(radius);
    }
}
