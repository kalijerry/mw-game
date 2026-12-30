//! 试玩大地图里的传送：踩台、按需在后台搭那一区、搭完发指令过去。

use super::Play;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant};

/// 大地图里的传送状态。
pub(in crate::voxel_app) struct TourState {
    tour: mw_trials::Tour,
    /// 进场时的竖直加载半径，离开高塔那一区时换回来。
    vertical: i32,
    /// 已经提示过名字的传送台。
    shown: Option<&'static str>,
    /// 正在后台搭的那一区，搭完出发。
    raising: Option<(mw_trials::Trip, Receiver<Result<(), String>>)>,
}

impl TourState {
    pub(super) fn new(vertical: i32) -> Self {
        Self {
            tour: mw_trials::Tour::new(),
            vertical,
            shown: None,
            raising: None,
        }
    }
}

fn name(id: &str) -> String {
    mw_ui::i18n::tr(&format!("ui.trial.{id}.name"))
}

fn raising_text(trip: &mw_trials::Trip) -> String {
    mw_ui::i18n::tr_args("desk.trial.raising", &[("name", &name(trip.to.id))])
}

impl Play {
    /// 大地图里每帧看一眼有没有踩在传送台上、后台搭好了没有。
    pub(in crate::voxel_app) fn step_tour(&mut self, dt: Duration) {
        let Some(mut state) = self.tour.take() else {
            return;
        };
        let feet = self.game.player().body.pos;
        let feet = [feet.x, feet.y, feet.z].map(f64::from);
        if let Some((trip, done)) = state.raising.take() {
            match done.try_recv() {
                Err(TryRecvError::Empty) => {
                    // 大场景要搭几十秒，提示过期了就补上，免得像是没反应。
                    self.notices.push_dedup(
                        raising_text(&trip),
                        Duration::from_secs(6),
                        Instant::now(),
                    );
                    state.raising = Some((trip, done));
                }
                Ok(Ok(())) => self.depart(&state, trip),
                Ok(Err(e)) => self.drop_trip(&mut state, &trip, &e),
                Err(e) => self.drop_trip(&mut state, &trip, &e.to_string()),
            }
        } else {
            match state.tour.step(feet, dt) {
                mw_trials::Step::Away => state.shown = None,
                mw_trials::Step::Waiting(to) => {
                    if state.shown.replace(to.id) != Some(to.id) {
                        let text = if to.id == mw_trials::MAP_ID {
                            mw_ui::i18n::tr("desk.trial.pad_home")
                        } else {
                            mw_ui::i18n::tr_args("desk.trial.pad", &[("name", &name(to.id))])
                        };
                        self.set_notice(text);
                    }
                }
                mw_trials::Step::Resetting(to) => {
                    if state.shown.replace(to.id) != Some(to.id) {
                        let args = [("name", &*name(to.id))];
                        self.set_notice(mw_ui::i18n::tr_args("desk.trial.pad_again", &args));
                    }
                }
                mw_trials::Step::Go(trip) if trip.raise => self.raise_zone(&mut state, trip),
                mw_trials::Step::Go(trip) => self.depart(&state, trip),
            }
        }
        self.tour = Some(state);
    }

    /// 本帧各传送台上方的牌子：位置和去处。
    pub(in crate::voxel_app) fn tour_signs(&self, eye: glam::DVec3) -> Vec<(glam::DVec3, String)> {
        let Some(state) = &self.tour else {
            return Vec::new();
        };
        let signs = state.tour.signs(eye.to_array());
        signs
            .map(|s| {
                let text = if s.again {
                    mw_ui::i18n::tr_args("desk.trial.sign_again", &[("name", &name(s.to.id))])
                } else if s.to.id == mw_trials::MAP_ID {
                    mw_ui::i18n::tr("desk.trial.sign_home")
                } else {
                    name(s.to.id)
                };
                (s.at.into(), text)
            })
            .collect()
    }

    fn raise_zone(&mut self, state: &mut TourState, trip: mw_trials::Trip) {
        let Some(host) = &self.host else {
            return;
        };
        let (service, id) = (host.service(), trip.to.id);
        let (reply, done) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = reply.send(mw_trials::raise(&service, id).map_err(|e| format!("{e:#}")));
        });
        self.set_notice(raising_text(&trip));
        state.raising = Some((trip, done));
    }

    fn drop_trip(&mut self, state: &mut TourState, trip: &mw_trials::Trip, error: &str) {
        state.tour.forget(trip.to.id);
        self.set_notice(super::failed(error));
    }

    fn depart(&mut self, state: &TourState, trip: mw_trials::Trip) {
        self.game.set_vertical_view(state.vertical);
        self.sync_host_range(self.game.view_distance());
        self.gpu.fit_fog(self.game.view_distance());
        self.apply_trial_look(trip.to);
        self.entry_commands = trip.commands;
        self.send_entry_commands();
        self.finish_trial_entry(trip.to);
    }
}
