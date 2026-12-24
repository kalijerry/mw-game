//! 机器窗口里的阀门控件：进汽阀按 0% 至 150% 七档调节；上限为 1 的是开关阀（泄压阀），点一下开或关。
//!
//! 界面只管显示与点击，不知道阀门从哪来：设备在 [`crate::machine::MachineModel::valve`] 里给出设定，
//! 点击后界面调用 [`crate::machine::MachineModel::set_valve`]，由设备去落实。百分比以叶轮默认进汽量为 100%。

use crate::draw::{Align, DrawList, FontStyle, Rect};
use crate::skin::Look;
use crate::tokens::{Radius, FONT_MICRO};
use crate::widgets::tooltip_lines;

/// 进汽阀的当前设定（毫升/秒）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ValveSetting {
    /// 现在有效的进汽量。
    pub now: u64,
    /// 叶轮的默认进汽量，按钮上的 100%。
    pub default: u64,
    /// 叶轮允许的最大进汽量。
    pub max: u64,
}

/// 把 0 到最大值六等分，共七档。
const STEPS: u64 = 6;

impl ValveSetting {
    /// 开关阀：上限记 1，现值 1 开、0 关，默认值 1 表示正由信号控制。
    pub fn is_switch(&self) -> bool {
        self.max == 1
    }

    /// 当前所在的档，0 至 6，取最近的一档。
    fn step(&self) -> u64 {
        if self.max == 0 {
            return 0;
        }
        ((self.now.min(self.max) * STEPS * 2 + self.max) / (self.max * 2)).min(STEPS)
    }

    /// 点击后的进汽量：往大一档，满档回到 0；`back` 反向。
    pub fn next(&self, back: bool) -> u64 {
        if self.is_switch() {
            return u64::from(self.now == 0);
        }
        let n = STEPS + 1;
        let to = (self.step() + if back { n - 1 } else { 1 }) % n;
        self.max * to / STEPS
    }

    /// 相对默认进汽量的百分比。
    pub fn percent(&self) -> u64 {
        self.now * 100 / self.default.max(1)
    }
}

/// 点击：指针在按钮上就让设备换进汽量并返回 `true`，右键倒退。
pub(crate) fn click(
    machine: &mut dyn crate::machine::MachineModel,
    origin: (f32, f32),
    pointer: (f32, f32),
    back: bool,
) -> bool {
    let Some(valve) = machine.valve() else {
        return false;
    };
    let hit = crate::machine_recipe::button_rect(origin).contains(pointer.0, pointer.1);
    if hit && !(valve.is_switch() && valve.default == 1) {
        machine.set_valve(valve.next(back));
    }
    hit
}

/// 绘制 7 档进汽阀刻度分段调节控件；指针悬停时展示精确 mL/s 读数。
pub(crate) fn draw(
    out: &mut DrawList,
    origin: (f32, f32),
    valve: ValveSetting,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let rect = crate::machine_recipe::button_rect(origin);
    let hover = rect.contains(pointer.0, pointer.1);
    let tokens = out.look.tokens();
    let rad = if out.look == Look::Classic {
        Radius::R0.corners()
    } else {
        Radius::R2.corners()
    };
    let bg = if hover {
        tokens.surface_elevated
    } else {
        tokens.surface_recessed
    };
    out.fill_rounded(rect, rad, bg);
    out.frame_rounded(
        rect,
        rad,
        if hover {
            tokens.border_focus
        } else {
            tokens.border_default
        },
        1.0,
    );

    if valve.is_switch() {
        return draw_switch(out, rect, valve, pointer, screen);
    }
    let pct = valve.percent();
    let label = crate::i18n::tr_args("ui.machine.valve", &[("pct", &pct.to_string())]);
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + 2.0,
        label,
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some((rect.w - 6.0).max(0.0)),
        if pct > 100 {
            tokens.func_power.fg
        } else if pct == 0 {
            tokens.text_secondary
        } else {
            tokens.func_logistics.fg
        },
        Align::Center,
    );

    // 底部 7 档（0%..=150%）刻度分段条（第 0 档表示关阀，第 1..=6 档对应 25%..=150%）。
    let step = valve.step();
    let seg_count = (STEPS + 1) as usize;
    let gap = 2.0;
    let bar_x = rect.x + 5.0;
    let bar_w = (rect.w - 10.0).max(seg_count as f32);
    let seg_w = ((bar_w - gap * (seg_count - 1) as f32) / seg_count as f32).max(2.0);
    let seg_y = rect.bottom() - 6.0;
    for i in 0..seg_count {
        let sx = bar_x + i as f32 * (seg_w + gap);
        let active = (i as u64) <= step && !(i == 0 && step > 0);
        let fill = if !active {
            tokens.border_subtle.with_alpha(120)
        } else if i == 0 {
            tokens.text_disabled
        } else if i >= 5 {
            tokens.func_power.fg
        } else {
            tokens.func_logistics.fg
        };
        let h = if i == 4 { 4.5 } else { 3.5 };
        out.fill(Rect::new(sx, seg_y + (4.5 - h), seg_w, h), fill);
    }

    if hover {
        let hint = crate::i18n::tr("ui.machine.valve_hint");
        let tip = crate::i18n::tr_args(
            "ui.machine.valve_tip",
            &[
                ("now", &valve.now.to_string()),
                ("max", &valve.max.to_string()),
            ],
        );
        tooltip_lines(out, &[&hint, &tip], pointer.0, pointer.1, screen);
    }
}

/// 开关阀：按钮上写开或关，悬停说明点了会怎样。
fn draw_switch(
    out: &mut DrawList,
    rect: Rect,
    valve: ValveSetting,
    pointer: (f32, f32),
    screen: (f32, f32),
) {
    let tokens = out.look.tokens();
    let open = valve.now != 0;
    let (label, color) = if open {
        ("ui.machine.valve_open", tokens.func_logistics.fg)
    } else {
        ("ui.machine.valve_closed", tokens.text_secondary)
    };
    out.styled_text(
        rect.x + rect.w * 0.5,
        rect.y + (rect.h - FONT_MICRO) * 0.5,
        crate::i18n::tr(label),
        FONT_MICRO,
        FontStyle::MonoNumeric,
        Some((rect.w - 6.0).max(0.0)),
        color,
        Align::Center,
    );
    if rect.contains(pointer.0, pointer.1) {
        let hint = crate::i18n::tr(if valve.default == 1 {
            "ui.machine.valve_signal"
        } else {
            "ui.machine.valve_switch"
        });
        tooltip_lines(out, &[&hint], pointer.0, pointer.1, screen);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valve(now: u64) -> ValveSetting {
        ValveSetting {
            now,
            default: 200,
            max: 300,
        }
    }

    #[test]
    fn clicking_steps_through_seven_levels_and_wraps() {
        // 上限 300，每档 50：0、50、100、150、200（默认，100%）、250、300（150%）。
        let mut now = 0;
        let mut seen = Vec::new();
        for _ in 0..8 {
            now = valve(now).next(false);
            seen.push(now);
        }
        assert_eq!(seen, [50, 100, 150, 200, 250, 300, 0, 50]);
        assert_eq!(valve(0).next(true), 300);
        assert_eq!(valve(200).percent(), 100);
        assert_eq!(valve(300).percent(), 150);
    }

    #[test]
    fn a_switch_valve_just_flips() {
        let shut = ValveSetting {
            now: 0,
            default: 0,
            max: 1,
        };
        assert!(shut.is_switch());
        assert_eq!(shut.next(false), 1);
        assert_eq!(ValveSetting { now: 1, ..shut }.next(true), 0);
    }

    #[test]
    fn an_off_grid_value_snaps_to_the_nearest_level_first() {
        assert_eq!(valve(120).next(false), 150);
        assert_eq!(valve(120).next(true), 50);
        assert_eq!(valve(999).next(false), 0, "超过上限按满档算");
    }
}
