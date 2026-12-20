//! 经权限检查后才允许改天气与视觉相位。游戏时间始终继续推进。
use super::Wildlife;
use crate::authority::ChatStatus;
use mw_world::environment::{WEATHER_CLEAR, WEATHER_RAIN, WEATHER_THUNDER};

fn hours(text: &str) -> Option<f64> {
    let h = match text {
        "sunrise" => 6.,
        "day" => 8.,
        "noon" => 12.,
        "sunset" => 18.,
        "night" => 20.,
        "midnight" => 0.,
        _ => match text.split_once(':') {
            Some((h, m)) => {
                let m = m.parse::<f64>().ok()?;
                if !(0. ..60.).contains(&m) {
                    return None;
                }
                h.parse::<f64>().ok()? + m / 60.
            }
            None => text.parse().ok()?,
        },
    };
    (0. ..24.).contains(&h).then_some(h)
}

impl Wildlife {
    pub(in crate::authority) fn adjust(&mut self, name: &str, args: &[&str]) -> ChatStatus {
        let view = self.env.env.view(&self.weather);
        let day = view.day_length_ms as f64;
        let current = 24. * view.phase_ms as f64 / day;
        let Some(revision) = self.env.revision.checked_add(1) else {
            return ChatStatus::Unavailable;
        };
        match (name, args) {
            ("time", ["query"]) => return ChatStatus::Time((current as f32).min(23.999998)),
            ("time", ["stop"]) => self.frozen = true,
            ("time", ["start"]) => self.frozen = false,
            ("time", ["add", delta]) => {
                let Some(delta) = delta.parse::<f64>().ok().filter(|v| v.is_finite()) else {
                    return ChatStatus::Invalid;
                };
                let phase =
                    ((current + delta.rem_euclid(24.)).rem_euclid(24.) / 24. * day).round() as u64;
                self.env.env.set_time_of_day(phase)
            }
            ("time", [v] | ["set", v]) => {
                let Some(h) = hours(v) else {
                    return ChatStatus::Invalid;
                };
                self.env.env.set_time_of_day((h / 24. * day).round() as u64)
            }
            ("weather", [v]) => {
                let key = match *v {
                    "clear" => WEATHER_CLEAR,
                    "rain" => WEATHER_RAIN,
                    "thunder" => WEATHER_THUNDER,
                    id => id,
                };
                if self.env.env.set_weather(key, &self.weather).is_err() {
                    return ChatStatus::Invalid;
                }
            }
            _ => return ChatStatus::Invalid,
        }
        self.env.revision = revision;
        ChatStatus::Ok
    }
}
