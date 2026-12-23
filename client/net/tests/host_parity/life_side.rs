//! [`Side`] 在生死、时间和维度上的动作。

use crate::side::Side;
use mw_play::TimeOfDay;
use mw_player::FrameInput;
use std::time::{Duration, Instant};

impl Side {
    pub fn note(&mut self, label: &str, value: impl std::fmt::Display) {
        self.seen.push((label.into(), value.to_string()));
    }

    /// 离场地原点的水平和竖直距离，按“在场地附近”“远处”记，免得逐帧走路的零头算成差异。
    pub fn from_origin(&self) -> &'static str {
        let o = self.at(0, 0, 0);
        let p = self.game.player().body.pos;
        let flat = (p.x - o.x as f64).hypot(p.z - o.z as f64);
        match (flat < 12.0, (p.y - o.y as f64).abs() < 3.0) {
            (true, true) => "场地附近",
            (true, false) => "场地上下",
            _ => "远处",
        }
    }

    pub fn time(&mut self, preset: &str) {
        match &self.net {
            Some(net) => net.server_command(format!("/time set {preset}")),
            None => self.game.set_time_of_day(TimeOfDay::Midnight),
        }
        self.until("到夜里", |s| s.game.environment_view().is_night);
    }

    pub fn dim(&mut self, id: &str) {
        match &self.net {
            Some(net) => net.server_command(format!("/dim {id}")),
            None => {
                self.game.dim_command(id).unwrap();
            }
        }
        // 走两步，让会话有请求发出去。
        self.walking = self.net.is_some();
        let start = Instant::now();
        while self.game.active_dimension().as_str() != id && start.elapsed().as_secs() < 20 {
            let movement = mw_player::MoveInput {
                forward: 1.,
                ..Default::default()
            };
            self.frame(FrameInput {
                movement,
                ..Default::default()
            });
        }
        self.walking = false;
        self.until("换过去", |s| s.game.active_dimension().as_str() == id);
        // 落点和区块要一会儿才到。
        let deadline = Instant::now() + Duration::from_secs(4);
        while Instant::now() < deadline {
            self.frame(FrameInput::default());
        }
    }
}
