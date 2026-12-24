//! 从 `queue` 拆出：`tick`、`finish_action_wait`、`finish_command_wait`。

use super::*;

impl TaskRunner {
    /// 推进一帧，返回本帧需要宿主执行的动作。
    pub fn tick(&mut self, now: Instant) -> TickStep {
        let dt = self
            .last_tick
            .map(|t| now.saturating_duration_since(t))
            .unwrap_or(Duration::ZERO);
        self.last_tick = Some(now);

        match self.active.as_mut() {
            None => TickStep::Pending,
            Some(ActiveTask::Act {
                started,
                elapsed,
                target,
                ..
            }) => {
                if !*started {
                    *started = true;
                    return TickStep::StartAct;
                }
                *elapsed += dt;
                if *elapsed >= *target {
                    let Some(ActiveTask::Act {
                        req,
                        events_from,
                        reply,
                        ..
                    }) = self.active.take()
                    else {
                        unreachable!()
                    };
                    TickStep::FinishAct {
                        act: req,
                        events_from,
                        reply,
                    }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::Wait {
                elapsed, target, ..
            }) => {
                *elapsed += dt;
                if *elapsed >= *target {
                    let Some(ActiveTask::Wait {
                        events_from, reply, ..
                    }) = self.active.take()
                    else {
                        unreachable!()
                    };
                    TickStep::FinishWait { events_from, reply }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::Frames { remaining, .. }) => {
                *remaining = remaining.saturating_sub(1);
                if *remaining == 0 {
                    let Some(ActiveTask::Frames { total, reply, .. }) = self.active.take() else {
                        unreachable!()
                    };
                    TickStep::FinishFrames { total, reply }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::Interact {
                sent_press,
                frames_left,
                ..
            }) => {
                if !*sent_press {
                    *sent_press = true;
                    return TickStep::PressInteract;
                }
                *frames_left = frames_left.saturating_sub(1);
                if *frames_left == 0 {
                    let Some(ActiveTask::Interact { reply, .. }) = self.active.take() else {
                        unreachable!()
                    };
                    TickStep::FinishInteract { reply }
                } else {
                    TickStep::Pending
                }
            }
            Some(ActiveTask::ActionWait { sent_frames, .. }) => {
                *sent_frames += 1;
                let timed_out = *sent_frames >= 30;
                let Some(ActiveTask::ActionWait { reply, .. }) = self.active.as_ref() else {
                    unreachable!()
                };
                let reply = reply.clone();
                if timed_out {
                    self.active.take();
                }
                TickStep::PollAction { timed_out, reply }
            }
            Some(ActiveTask::CommandWait {
                elapsed,
                target,
                reply,
                ..
            }) => {
                *elapsed += dt;
                if *elapsed >= *target {
                    let Some(ActiveTask::CommandWait { before, reply, .. }) = self.active.take()
                    else {
                        unreachable!()
                    };
                    TickStep::PollCommand {
                        timed_out: true,
                        before: Some(before),
                        reply,
                    }
                } else {
                    TickStep::PollCommand {
                        timed_out: false,
                        before: None,
                        reply: reply.clone(),
                    }
                }
            }
        }
    }

    /// `ActionWait` 在收到结果后结束。
    pub fn finish_action_wait(&mut self) {
        if matches!(self.active, Some(ActiveTask::ActionWait { .. })) {
            self.active.take();
        }
    }

    /// `CommandWait` 在收到服务端回执后结束。
    pub fn finish_command_wait(&mut self) {
        if matches!(self.active, Some(ActiveTask::CommandWait { .. })) {
            self.active.take();
        }
    }
}
