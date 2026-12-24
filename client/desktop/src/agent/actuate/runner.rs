//! 跨帧平滑原语状态机推进实现（`look_delta`、`hold`、`drag`）。

use super::{ActiveActuate, ActuateRunner, ActuateStep};
use crate::agent::parse_input::{MouseAction, MouseReq};
use serde_json::json;
use std::time::{Duration, Instant};

impl ActuateRunner {
    /// 推进一帧并返回宿主需执行的输入动作。
    pub fn tick(&mut self, now: Instant) -> ActuateStep {
        let dt = self
            .last_tick
            .map(|t| now.saturating_duration_since(t))
            .unwrap_or(Duration::ZERO);
        self.last_tick = Some(now);
        match self.active.as_mut() {
            None => ActuateStep::Idle,
            Some(ActiveActuate::LookDelta { .. }) => self.step_look(dt),
            Some(ActiveActuate::Hold { .. }) => self.step_hold(dt),
            Some(ActiveActuate::Drag { .. }) => self.step_drag(dt),
        }
    }

    fn step_look(&mut self, dt: Duration) -> ActuateStep {
        let Some(ActiveActuate::LookDelta {
            dyaw_deg,
            dpitch_deg,
            applied_yaw_deg,
            applied_pitch_deg,
            elapsed,
            duration,
            ..
        }) = self.active.as_mut()
        else {
            return ActuateStep::Idle;
        };
        *elapsed += dt;
        let frac = progress(*elapsed, *duration);
        let sy = *dyaw_deg * frac - *applied_yaw_deg;
        let sp = *dpitch_deg * frac - *applied_pitch_deg;
        *applied_yaw_deg += sy;
        *applied_pitch_deg += sp;
        let done = (*elapsed >= *duration).then(|| {
            let Some(ActiveActuate::LookDelta {
                applied_yaw_deg,
                applied_pitch_deg,
                clamped,
                duration,
                reply,
                ..
            }) = self.active.take()
            else {
                unreachable!()
            };
            (
                reply,
                json!({
                    "ok": true,
                    "applied_yaw_deg": applied_yaw_deg,
                    "applied_pitch_deg": applied_pitch_deg,
                    "clamped": clamped,
                    "duration_ms": duration.as_millis() as u64,
                }),
            )
        });
        ActuateStep::ApplyLook {
            dyaw_rad: sy.to_radians(),
            dpitch_rad: sp.to_radians(),
            done,
        }
    }

    fn step_hold(&mut self, dt: Duration) -> ActuateStep {
        let Some(ActiveActuate::Hold {
            binds,
            started,
            elapsed,
            target,
            ..
        }) = self.active.as_mut()
        else {
            return ActuateStep::Idle;
        };
        if !*started {
            *started = true;
            return ActuateStep::BindInputs {
                binds: binds.clone(),
                down: true,
                done: None,
            };
        }
        *elapsed += dt;
        if *elapsed < *target {
            return ActuateStep::Idle;
        }
        let Some(ActiveActuate::Hold {
            binds,
            actions,
            release,
            target,
            reply,
            ..
        }) = self.active.take()
        else {
            unreachable!()
        };
        let action_label = super::format_hold_action(&actions);
        ActuateStep::BindInputs {
            binds,
            down: !release,
            done: Some((
                reply,
                json!({
                    "ok": true,
                    "action": action_label,
                    "actions": actions,
                    "duration_ms": target.as_millis() as u64,
                    "released": release,
                }),
            )),
        }
    }

    fn step_drag(&mut self, dt: Duration) -> ActuateStep {
        let Some(ActiveActuate::Drag {
            from,
            to,
            button,
            started,
            elapsed,
            duration,
            ..
        }) = self.active.as_mut()
        else {
            return ActuateStep::Idle;
        };
        if !*started {
            *started = true;
            return ActuateStep::PointerStep {
                req: MouseReq {
                    x: from[0],
                    y: from[1],
                    button: *button,
                    action: MouseAction::Down,
                    scroll: 0.0,
                },
                done: None,
            };
        }
        *elapsed += dt;
        let frac = progress(*elapsed, *duration);
        let x = from[0] + (to[0] - from[0]) * frac;
        let y = from[1] + (to[1] - from[1]) * frac;
        let finished = *elapsed >= *duration;
        let (action, button) = (
            if finished {
                MouseAction::Up
            } else {
                MouseAction::Move
            },
            *button,
        );
        let done = finished.then(|| {
            let Some(ActiveActuate::Drag {
                from, to, reply, ..
            }) = self.active.take()
            else {
                unreachable!()
            };
            (reply, json!({"ok": true, "from": from, "to": to}))
        });
        ActuateStep::PointerStep {
            req: MouseReq {
                x,
                y,
                button,
                action,
                scroll: 0.0,
            },
            done,
        }
    }
}

fn progress(elapsed: Duration, duration: Duration) -> f32 {
    if duration.is_zero() {
        1.0
    } else {
        (elapsed.as_secs_f32() / duration.as_secs_f32()).clamp(0.0, 1.0)
    }
}
