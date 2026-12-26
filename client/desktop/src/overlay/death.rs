//! 游戏里自动落下的地图标记：死亡点（个数与命名在路标域）与遗迹档案给出的矿床。

use super::Overlay;
use mw_chat::Kind;
use mw_play::Death;
use mw_ui::i18n::tr_args;
use mw_world::Coord;

/// 格式化死亡原因文本；若掉落了遗物箱则附带统一标记。
pub(super) fn format_death_cause(cause: &str, has_relic: bool) -> String {
    if has_relic {
        tr_args("desk.death.relic", &[("cause", cause)])
    } else {
        cause.to_string()
    }
}

impl Overlay {
    /// 玩家死了：写进聊天、显示死亡画面，并在地图上记一个死亡点。
    pub fn on_death(&mut self, d: &Death) {
        let cause = d.source.cause();
        self.death_cause = Some(format_death_cause(cause, d.relic.is_some()));
        let at = [
            d.at.x.floor() as Coord,
            d.at.y.floor() as Coord,
            d.at.z.floor() as Coord,
        ];
        self.chat.say(
            Kind::System,
            tr_args(
                "desk.death.msg",
                &[
                    ("cause", cause),
                    ("x", &at[0].to_string()),
                    ("y", &at[1].to_string()),
                    ("z", &at[2].to_string()),
                ],
            ),
            self.now,
        );
        if !self.waypoints.is_remote() {
            if let Err(e) = self
                .waypoints
                .record_death_with_history(at, self.keep_death_history)
            {
                self.say_fail(tr_args("desk.overlay.waypoints_failed", &[("err", &e)]));
            }
        }
    }

    /// 把档案柜给出的矿床记到地图上；同名标记已经有了就不重复记。
    pub fn on_archive_mark(&mut self, name: &str, at: [Coord; 3]) {
        if self.waypoints.find(name).is_some() {
            return;
        }
        if let Err(e) = self.waypoints.add(name, at) {
            self.say_fail(tr_args("desk.overlay.waypoints_failed", &[("err", &e)]));
        }
    }

    /// 重生后收起死亡画面。
    pub fn on_respawn(&mut self) {
        self.death_cause = None;
    }
}
