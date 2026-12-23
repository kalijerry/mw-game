//! 跨帧代理任务状态机：按实时秒或帧数推进，不阻塞渲染主循环。

use super::command_wait::ChatMark;
use super::parse::ActReq;
use serde_json::Value;
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// 跨帧执行的任务。
pub enum ActiveTask {
    /// 持续按住逻辑输入，到期后释放并应答。
    Act {
        req: ActReq,
        started: bool,
        elapsed: Duration,
        target: Duration,
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// 等待实时秒数后应答。
    Wait {
        elapsed: Duration,
        target: Duration,
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// 等待指定渲染帧数后应答。
    Frames {
        remaining: u32,
        total: u32,
        reply: mpsc::Sender<Value>,
    },
    /// 等待一次 `queue_action` 在下一模拟步产出结果后应答。
    ActionWait {
        sent_frames: u32,
        reply: mpsc::Sender<Value>,
    },
    /// 等待联机/本地服务指令在聊天栏返回回执后应答。
    CommandWait {
        before: ChatMark,
        elapsed: Duration,
        target: Duration,
        reply: mpsc::Sender<Value>,
    },
    /// 触发一次右键交互脉冲后松开。
    Interact {
        sent_press: bool,
        frames_left: u32,
        reply: mpsc::Sender<Value>,
    },
}

/// 单帧推进的阶段结果。
pub enum TickStep {
    /// 本帧尚未结束，继续保持。
    Pending,
    /// `Act` 任务需要立即按下绑定输入。
    StartAct,
    /// `Act` 任务结束，需要释放绑定输入并发送回复。
    FinishAct {
        act: ActReq,
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// `Wait` 任务结束。
    FinishWait {
        events_from: u64,
        reply: mpsc::Sender<Value>,
    },
    /// `Frames` 任务结束。
    FinishFrames {
        total: u32,
        reply: mpsc::Sender<Value>,
    },
    /// `Interact` 任务需按下右键。
    PressInteract,
    /// `Interact` 任务需松开右键并结束。
    FinishInteract { reply: mpsc::Sender<Value> },
    /// `ActionWait` 任务需轮询 `ActionResult`（`timed_out` 表示超过等待帧数）。
    PollAction {
        timed_out: bool,
        reply: mpsc::Sender<Value>,
    },
    /// `CommandWait` 任务需轮询服务端聊天回执（超时时携带 `before` 快照）。
    PollCommand {
        timed_out: bool,
        before: Option<ChatMark>,
        reply: mpsc::Sender<Value>,
    },
}

/// 代理跨帧任务槽（同一时刻最多运行一个阻塞型任务，其余排队等待）。
#[derive(Default)]
pub struct TaskRunner {
    active: Option<ActiveTask>,
    last_tick: Option<Instant>,
}

impl TaskRunner {
    /// 当前是否有正在执行的跨帧任务。
    pub fn busy(&self) -> bool {
        self.active.is_some()
    }

    /// 取出当前 `Act` 请求的引用（用于按下或松开对应按键）。
    pub fn current_act(&self) -> Option<&ActReq> {
        match &self.active {
            Some(ActiveTask::Act { req, .. }) => Some(req),
            _ => None,
        }
    }

    /// 取出当前 `CommandWait` 的聊天快照引用（未超时轮询时避免每帧克隆）。
    pub fn current_command_mark(&self) -> Option<&ChatMark> {
        match &self.active {
            Some(ActiveTask::CommandWait { before, .. }) => Some(before),
            _ => None,
        }
    }

    /// 安装新任务（要求当前空闲）。
    pub fn start(&mut self, task: ActiveTask, now: Instant) {
        self.active = Some(task);
        self.last_tick = Some(now);
    }

    /// 取消当前任务并发送失败应答。
    pub fn cancel(&mut self, reason: &str) {
        let Some(task) = self.active.take() else {
            return;
        };
        let err = super::err_json(reason);
        match task {
            ActiveTask::Act { reply, .. }
            | ActiveTask::Wait { reply, .. }
            | ActiveTask::Frames { reply, .. }
            | ActiveTask::ActionWait { reply, .. }
            | ActiveTask::CommandWait { reply, .. }
            | ActiveTask::Interact { reply, .. } => {
                let _ = reply.send(err);
            }
        }
    }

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

#[cfg(test)]
mod tests;
